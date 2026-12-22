//! Moving through the air: falling (with gravity) and flying up (splashes).

use macroquad::rand::gen_range;

use super::{World, random_direction};

/// How much faster a falling cell gets each step, in cells per step.
const GRAVITY: f32 = 0.2;

/// The fastest a cell can fall, in cells per step.
const MAX_FALL_SPEED: f32 = 6.0;

/// The chance per step that a grain falling through the air also shifts
/// one cell sideways. Makes falling sand spread a little, like real grains
/// tumbling.
const AIR_DRIFT_CHANCE: f32 = 0.05;

// `pub(super)` makes a method visible to the parent module (`world`) and
// its other files; plain `fn` would keep it private to this file.
impl World {
    /// Free fall for the cell at (x, y), which has empty space below it.
    ///
    /// The cell speeds up by GRAVITY each step and then drops that many
    /// cells. The speed is rounded up or down at random (1.3 means "1 cell,
    /// sometimes 2"), so grains that start falling together soon drift
    /// apart instead of moving as one solid block.
    pub(super) fn fall(&mut self, x: i32, y: i32) {
        let index = self.index(x, y);
        let velocity = (self.cells[index].velocity + GRAVITY).min(MAX_FALL_SPEED);
        self.cells[index].velocity = velocity;
        let distance = (velocity + gen_range(0.0, 1.0)) as i32; // `as i32` rounds down

        if distance == 0 {
            // Too slow to move this step, but still falling: stay awake.
            self.wake_around(x, y);
            return;
        }

        // Mostly straight down; now and then the first cell of the move
        // goes one to the side.
        let mut drift = if gen_range(0.0, 1.0) < AIR_DRIFT_CHANCE {
            random_direction()
        } else {
            0
        };
        let mover = self.cells[index].material;
        let (mut x, mut y) = (x, y);
        for _ in 0..distance {
            if !self.is_open_for(mover, x, y + 1) {
                // Hit something. The speed is kept until the next step, so
                // water can tell how hard it landed (and splash).
                return;
            }
            if drift != 0 && !self.is_open_for(mover, x + drift, y + 1) {
                drift = 0; // no room to drift, go straight
            }
            self.try_move(x, y, x + drift, y + 1);
            x += drift;
            y += 1;
            drift = 0;
        }
    }

    /// A splash drop flying upward. Gravity slows it down until it starts
    /// falling again. The first cell of each step's move goes to the side,
    /// so drops fly outward in small arcs.
    pub(super) fn rise(&mut self, x: i32, y: i32) {
        let index = self.index(x, y);
        let velocity = self.cells[index].velocity + GRAVITY;
        self.cells[index].velocity = velocity; // 0 or more: falls from next step
        let distance = (-velocity + gen_range(0.0, 1.0)) as i32;
        self.wake_around(x, y); // keep updating while in the air

        let mut side = self.cells[index].flow as i32;
        let mover = self.cells[index].material;
        let (mut x, mut y) = (x, y);
        for _ in 0..distance {
            if !self.is_open_for(mover, x + side, y - 1) {
                side = 0;
            }
            if !self.is_open_for(mover, x + side, y - 1) {
                let index = self.index(x, y);
                self.cells[index].velocity = 0.0; // hit a ceiling
                return;
            }
            self.try_move(x, y, x + side, y - 1);
            x += side;
            y -= 1;
            side = 0;
        }
    }

    /// Called when the cell at (x, y) can't fall freely because something
    /// is right below it. If that something is itself falling, this cell is
    /// falling too, just held up for a moment: it keeps speeding up, so a
    /// falling clump stays together. Otherwise it has landed and stops.
    pub(super) fn blocked(&mut self, x: i32, y: i32) {
        let below_is_falling =
            self.in_bounds(x, y + 1) && self.cells[self.index(x, y + 1)].velocity > 0.0;
        let index = self.index(x, y);
        self.cells[index].velocity = if below_is_falling {
            (self.cells[index].velocity + GRAVITY).min(MAX_FALL_SPEED)
        } else {
            0.0
        };
    }
}
