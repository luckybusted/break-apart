//! Gases (smoke and steam): rise, drift, and fade away.

use macroquad::rand::gen_range;

use super::{World, random_direction};
use crate::material::Material;

/// The chance per step that a gas moves at all. Below 1, so it drifts up
/// lazily instead of shooting up in a straight line.
const GAS_MOVE_CHANCE: f32 = 0.7;

/// The chance that steam turns back into a water drop when it runs out,
/// instead of disappearing. That drop falls back down, like rain.
const CONDENSE_CHANCE: f32 = 0.4;

// `pub(super)` makes a method visible to the parent module (`world`) and
// its other files; plain `fn` would keep it private to this file.
impl World {
    /// Smoke and steam: fade away after a while (steam may turn back into
    /// water), and meanwhile drift upward, wobbling from side to side.
    /// Gases also rise through liquids, bubbling up through water.
    pub(super) fn update_gas(&mut self, x: i32, y: i32) {
        // Gases change every step (they fade), so they stay awake.
        self.wake_around(x, y);
        let index = self.index(x, y);
        if self.cells[index].life == 0 {
            let condenses = self.cells[index].material == Material::Steam
                && gen_range(0.0, 1.0) < CONDENSE_CHANCE;
            let leftover = if condenses {
                Material::Water
            } else {
                Material::Empty
            };
            self.transform(x, y, leftover);
            return;
        }
        self.cells[index].life -= 1;

        if gen_range(0.0, 1.0) > GAS_MOVE_CHANCE {
            return;
        }
        // Up (with a random wobble to one side), then straight up, then
        // sideways, for when it's stuck under a ceiling.
        let wobble = gen_range(-1, 2); // -1, 0 or 1
        let side = random_direction();
        for (to_x, to_y) in [
            (x + wobble, y - 1),
            (x, y - 1),
            (x + side, y),
            (x - side, y),
        ] {
            if self.try_move(x, y, to_x, to_y) {
                return;
            }
        }
    }
}
