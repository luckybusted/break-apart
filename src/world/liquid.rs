//! Liquids: flowing, splashing, waves and (simplified) pressure.

use macroquad::prelude::vec2;
use macroquad::rand::gen_range;

use super::World;
use crate::chunk::CellRect;
use crate::material::Material;
use crate::sound::Sound;

/// The most water can slide sideways in one step.
/// Higher = water levels out faster.
const WATER_SPREAD: i32 = 8;

/// Water that lands faster than this (in cells per step) splashes.
const SPLASH_SPEED: f32 = 2.0;

/// How loud one splashing cell is.
const SPLASH_LOUDNESS: f32 = 0.05;

/// The chance that a hard-landing drop bounces up instead of spreading.
const SPLASH_BOUNCE_CHANCE: f32 = 0.25;

/// How much of its landing speed a bouncing drop keeps, going up.
const SPLASH_BOUNCE: f32 = 0.5;

/// Steps of sideways rushing that water gets from a hard landing, per cell
/// per step of landing speed. This is what makes waves.
const IMPACT_MOMENTUM: f32 = 3.0;

/// The chance per step that a liquid sinks straight down into a lighter
/// liquid below it (water into oil). Below 1, so the two mix for a moment
/// instead of trading places row by row.
const LIQUID_SINK_CHANCE: f32 = 0.5;

/// How far the edge of a body of water searches through it for the
/// highest point. See `level_out`.
const PRESSURE_REACH: i32 = 512;

/// How many cells the edge of a body of water can pull out from its highest
/// point per step. See `level_out`.
const LEVEL_MOVES_PER_STEP: usize = 3;

/// How many columns on each side of something are checked to find the
/// level of the liquid it's in. See `liquid_beside`.
const LIQUID_SIDE_COLUMNS: i32 = 3;

/// What `liquid_in_column` found in one column.
struct LiquidColumn {
    /// The y of the surface: the top edge of the highest liquid cell.
    surface: f32,
    /// The liquid's average weight.
    weight: f32,
    /// True if the liquid ends under something solid.
    covered: bool,
}

/// Liquid that something pushes aside (a loose object or the player) rises
/// this far (in columns) beside it. See `surface_spot`.
const POUR_REACH: i32 = 8;

// `pub(super)` makes a method visible to the parent module (`world`) and
// its other files; plain `fn` would keep it private to this file.
impl World {
    /// Liquids (water and oil): fall like sand. When they can't fall, they
    /// flow sideways toward lower spots. Landing hard makes them splash:
    /// they either bounce up or rush sideways across the surface, which
    /// looks like waves. A heavier liquid sinks through a lighter one (water
    /// through oil), so oil ends up floating on top.
    pub(super) fn update_liquid(&mut self, x: i32, y: i32) {
        let index = self.index(x, y);
        if self.cells[index].velocity < 0.0 {
            self.rise(x, y);
            return;
        }
        let liquid = self.cells[index].material;
        if self.is_open_for(liquid, x, y + 1) {
            self.fall(x, y);
            return;
        }

        let impact = self.cells[index].velocity;
        self.blocked(x, y);
        let landed = self.cells[index].velocity == 0.0;
        if landed && impact >= SPLASH_SPEED {
            self.noises
                .add(Sound::Splash, vec2(x as f32, y as f32), SPLASH_LOUDNESS);
            let room_above = self.is_open_for(liquid, x, y - 1);
            if room_above && gen_range(0.0, 1.0) < SPLASH_BOUNCE_CHANCE {
                self.cells[index].velocity = -impact * SPLASH_BOUNCE;
                self.wake_around(x, y);
                return;
            }
            self.cells[index].momentum = (impact * IMPACT_MOMENTUM) as u8;
        }

        let flow = self.cells[index].flow as i32;
        if self.can_move_to(x, y, x, y + 1) {
            if gen_range(0.0, 1.0) < LIQUID_SINK_CHANCE {
                self.try_move(x, y, x, y + 1);
                return;
            }
            // Not this time; stay awake to try again next step.
            self.wake_around(x, y);
        }
        if self.try_move(x, y, x + flow, y + 1) || self.try_move(x, y, x - flow, y + 1) {
            return;
        }
        if !self.flow_sideways(x, y) {
            self.level_out(x, y);
        }
    }

    /// Water that can't go down spreads sideways. It looks along the surface
    /// to each side (first in the direction it was already flowing) for a
    /// lower spot, a cell with empty space below, and moves toward it, up to
    /// WATER_SPREAD cells per step. With nowhere lower to go it stays put, so a flat surface
    /// settles quickly instead of jiggling forever. Momentum from a hard
    /// landing makes it rush sideways anyway, turning around at walls.
    /// Returns true if it moved.
    fn flow_sideways(&mut self, x: i32, y: i32) -> bool {
        let index = self.index(x, y);
        let flow = self.cells[index].flow as i32;
        let has_momentum = self.cells[index].momentum > 0;
        if has_momentum {
            self.cells[index].momentum -= 1;
            self.wake_around(x, y); // keep going next step
        }
        for dir in [flow, -flow] {
            let (distance, found_lower) = self.look_sideways(x, y, dir);
            if distance > 0 && (found_lower || has_momentum) {
                // Remember the direction. If the way ahead is blocked, turn
                // around for next step, so waves bounce off walls.
                let blocked_ahead = !found_lower && distance < WATER_SPREAD;
                let new_flow = if blocked_ahead { -dir } else { dir };
                self.cells[index].flow = new_flow as i8;
                return self.try_move(x, y, x + dir * distance, y);
            }
        }
        false
    }

    /// Water pressure, simplified. In real water, the weight of higher water
    /// pushes water out at the sides, so a pile of water spreads all at
    /// once. Here, a cell at the edge of a body of water (with an empty spot
    /// beside it) climbs through the water toward its highest point: inward
    /// along its row until there is water above, then up, and so on. If that
    /// highest point is above the edge, its top cell moves to the empty spot
    /// beside the edge.
    ///
    /// Without this, only the outermost cells of a pile of water can move,
    /// and it flattens as slowly as a sand pile. Every move takes water to a
    /// lower spot, so it always comes to rest; a flat pool doesn't move.
    fn level_out(&mut self, x: i32, y: i32) {
        let liquid = self.cells[self.index(x, y)].material;
        let flow = self.cells[self.index(x, y)].flow as i32;
        let Some(out) = [flow, -flow]
            .into_iter()
            .find(|&dir| self.is_open_for(liquid, x + dir, y))
        else {
            return; // not at an edge
        };

        // Climb inward (away from the empty spot) and up through the water,
        // and move the top cell out. Repeat a few times, each time from the
        // new edge, so big piles spread quickly.
        let inward = -out;
        let mut edge_x = x;
        for _ in 0..LEVEL_MOVES_PER_STEP {
            if !self.is_open_for(liquid, edge_x + out, y) {
                return;
            }
            let (mut top_x, mut top_y) = (edge_x, y);
            let mut steps = 0;
            while steps < PRESSURE_REACH {
                steps += 1;
                if self.get(top_x, top_y - 1) == Some(liquid) {
                    top_y -= 1; // water above: go up
                } else if self.get(top_x + inward, top_y) == Some(liquid) {
                    top_x += inward; // otherwise go further in
                } else {
                    break; // reached the top
                }
            }
            if top_y >= y {
                return; // the edge is already as high as it gets
            }
            self.swap_cells((top_x, top_y), (edge_x + out, y));
            self.wake_surface(top_y);
            edge_x += out;
        }
    }

    /// Looks from the water at (x, y) in direction `dir`, until something
    /// blocks the way. Returns how far it should slide this step (at most
    /// WATER_SPREAD cells) and whether there is a lower spot ahead. If the
    /// lower spot is close, the distance ends right above it.
    ///
    /// Looking much further than water moves per step matters: otherwise it
    /// can't "see" past a wide flat step, and the surface stays terraced.
    fn look_sideways(&self, x: i32, y: i32, dir: i32) -> (i32, bool) {
        let mut distance = 0;
        while self.can_move_to(x, y, x + dir * (distance + 1), y) {
            distance += 1;
            if self.can_move_to(x, y, x + dir * distance, y + 1) {
                return (distance.min(WATER_SPREAD), true);
            }
        }
        (distance.min(WATER_SPREAD), false)
    }

    /// The liquid beside something (a loose object or the player) that
    /// covers the columns `left` to `right` and the rows `top` to `bottom`,
    /// if any: the y of its surface (the top edge of the highest liquid
    /// cell) and its weight. Looks at a few columns on each side and
    /// averages them, so liquid just pushed aside on one side hardly changes
    /// the level.
    ///
    /// A column where the liquid ends under something solid (a floating
    /// plank, a ceiling) doesn't show where the surface is, so those only
    /// count if no column shows open liquid (in a flooded tunnel).
    pub fn liquid_beside(
        &self,
        left: i32,
        right: i32,
        top: i32,
        bottom: i32,
    ) -> Option<(f32, f32)> {
        let columns =
            (left - LIQUID_SIDE_COLUMNS..left).chain(right + 1..=right + LIQUID_SIDE_COLUMNS);
        let found: Vec<LiquidColumn> = columns
            .filter_map(|x| self.liquid_in_column(x, top, bottom))
            .collect();
        let open: Vec<&LiquidColumn> = found.iter().filter(|c| !c.covered).collect();
        let counted: Vec<&LiquidColumn> = if open.is_empty() {
            found.iter().collect()
        } else {
            open
        };
        if counted.is_empty() {
            return None;
        }
        let n = counted.len() as f32;
        let surface = counted.iter().map(|c| c.surface).sum::<f32>() / n;
        let weight = counted.iter().map(|c| c.weight).sum::<f32>() / n;
        Some((surface, weight))
    }

    /// Looks up column x from row `bottom` toward row `top`, for liquid.
    /// Solid cells at the bottom (ground beside the object) are skipped. If
    /// it then finds empty space, there's no liquid on this side (a drop
    /// falling past doesn't count). If it finds liquid, it follows it up to
    /// its surface (oil floating on water gives a weight in between).
    fn liquid_in_column(&self, x: i32, top: i32, bottom: i32) -> Option<LiquidColumn> {
        let mut y = bottom;
        while y >= top && self.get(x, y).is_some_and(|m| m.is_solid()) {
            y -= 1;
        }
        if y < top || !self.get(x, y).is_some_and(|m| m.is_liquid()) {
            return None;
        }
        let (mut weight_sum, mut count) = (0.0, 0);
        // Liquid more than 2 rows above the top covers it completely either
        // way, so stop looking there.
        while y >= top - 2 {
            match self.get(x, y) {
                Some(m) if m.is_liquid() => {
                    weight_sum += m.weight();
                    count += 1;
                    y -= 1;
                }
                _ => break,
            }
        }
        Some(LiquidColumn {
            surface: (y + 1) as f32,
            weight: weight_sum / count as f32,
            covered: y >= top - 2 && self.get(x, y).is_some_and(|m| m.is_solid()),
        })
    }

    /// A place for liquid pushed out of row `y` by something that covers the
    /// columns `left` to `right`: on top of the liquid beside it, at the
    /// lowest spot up to POUR_REACH columns away (the closest one, if several
    /// are equally low). In each column it goes up from row `y` through the
    /// liquid to the first empty cell.
    pub fn surface_spot(&self, left: i32, right: i32, y: i32) -> Option<(i32, i32)> {
        let mut best: Option<(i32, i32)> = None;
        for distance in 1..=POUR_REACH {
            for x in [left - distance, right + distance] {
                let mut top = y;
                while self.get(x, top).is_some_and(|m| m.is_liquid()) {
                    top -= 1;
                }
                if self.get(x, top) != Some(Material::Empty) || self.in_player_area(x, top) {
                    continue; // something solid, the edge of the world, or the player
                }
                // `is_none_or`: true if there's no best spot yet, or if this
                // one is lower (bigger y).
                if best.is_none_or(|(_, best_y)| top > best_y) {
                    best = Some((x, top));
                }
            }
        }
        best
    }

    /// Called when water leaves a cell in row `y`. That can open up a lower spot, or
    /// clear the way to one, for water anywhere along the surface (see
    /// `look_sideways`). So this wakes the whole row and the row above, not
    /// just the neighbors, or that water may sleep through it. (Water only
    /// moves into empty cells, so this happens only at the surface.)
    pub(super) fn wake_surface(&mut self, y: i32) {
        self.wake_area(CellRect {
            min_x: 0,
            min_y: y - 1,
            max_x: self.width as i32 - 1,
            max_y: y,
        });
    }
}
