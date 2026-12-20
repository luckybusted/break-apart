//! Sand: falls, piles up, sinks through water.

use macroquad::rand::gen_range;

use super::{World, random_direction};

/// The chance per step that a sand grain sinks into the water below it.
/// Less than 1, so every grain sinks slowly and on its own schedule.
const SINK_CHANCE: f32 = 0.2;

// `pub(super)` makes a method visible to the parent module (`world`) and
// its other files; plain `fn` would keep it private to this file.
impl World {
    /// Sand: fall through the air, speeding up; once landed, slide
    /// diagonally down. Sinks slowly through water.
    pub(super) fn update_sand(&mut self, x: i32, y: i32) {
        if self.is_open(x, y + 1) {
            self.fall(x, y);
            return;
        }
        self.blocked(x, y);
        // Straight down (only possible into water), then the two diagonals in
        // random order, so piles grow evenly.
        let dir = random_direction();
        for (to_x, to_y) in [(x, y + 1), (x + dir, y + 1), (x - dir, y + 1)] {
            if self.try_move_sand(x, y, to_x, to_y) {
                return;
            }
        }
    }

    /// Like `try_move`, but sinking into a liquid only works now and then
    /// (SINK_CHANCE), so grains sink one by one instead of in rows.
    fn try_move_sand(&mut self, x: i32, y: i32, to_x: i32, to_y: i32) -> bool {
        let into_liquid = self.get(to_x, to_y).is_some_and(|m| m.is_liquid());
        if into_liquid && self.can_move_to(x, y, to_x, to_y) && gen_range(0.0, 1.0) > SINK_CHANCE {
            // It could sink, just not this step. Stay awake to try again.
            self.wake_around(x, y);
            return false;
        }
        self.try_move(x, y, to_x, to_y)
    }
}
