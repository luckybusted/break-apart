//! The cell grid and the falling-sand simulation.

use macroquad::prelude::Image;
use macroquad::rand::gen_range;

use crate::chunk::{CHUNK_SIZE, CellRect, Chunk};
use crate::material::Material;

/// The most water can slide sideways in one step.
/// Higher = water levels out faster.
const WATER_SPREAD: i32 = 8;

/// Water that lands faster than this (in cells per step) splashes.
const SPLASH_SPEED: f32 = 2.0;

/// The chance that a hard-landing drop bounces up instead of spreading.
const SPLASH_BOUNCE_CHANCE: f32 = 0.25;

/// How much of its landing speed a bouncing drop keeps, going up.
const SPLASH_BOUNCE: f32 = 0.5;

/// Steps of sideways rushing that water gets from a hard landing, per cell
/// per step of landing speed. This is what makes waves.
const IMPACT_MOMENTUM: f32 = 3.0;

/// How far the edge of a body of water searches through it for the
/// highest point. See `level_out`.
const PRESSURE_REACH: i32 = 512;

/// How many cells the edge of a body of water can pull out from its highest
/// point per step. See `level_out`.
const LEVEL_MOVES_PER_STEP: usize = 3;

/// How much faster a falling cell gets each step, in cells per step.
const GRAVITY: f32 = 0.2;

/// The fastest a cell can fall, in cells per step.
const MAX_FALL_SPEED: f32 = 6.0;

/// The chance per step that a grain falling through the air also shifts
/// one cell sideways. Makes falling sand spread a little, like real grains
/// tumbling.
const AIR_DRIFT_CHANCE: f32 = 0.05;

/// The chance per step that a sand grain sinks into the water below it.
/// Less than 1, so every grain sinks slowly and on its own schedule.
const SINK_CHANCE: f32 = 0.2;

/// One pixel of the world.
#[derive(Clone, Copy)]
pub struct Cell {
    pub material: Material,
    /// Random darkening, picked once when the cell is painted.
    /// It travels with the cell when it moves, so you can see grains tumble.
    pub shade: u8,
    /// The step number in which this cell last moved. Used so a cell that
    /// already moved this step (e.g. sideways, into a spot we haven't
    /// scanned yet) doesn't get moved a second time.
    last_moved: u32,
    /// How fast the cell is falling, in cells per step. 0 = resting,
    /// negative = flying upward (a splash).
    velocity: f32,
    /// Water only: the direction it last flowed, -1 = left, +1 = right.
    /// Water keeps flowing the same way instead of picking a new random
    /// direction every step, which makes it spread much faster.
    flow: i8,
    /// Water only: how many more steps it keeps rushing sideways after a
    /// hard landing, even with no lower spot to flow to.
    momentum: u8,
}

impl Cell {
    const EMPTY: Cell = Cell {
        material: Material::Empty,
        shade: 0,
        last_moved: 0,
        velocity: 0.0,
        flow: 1,
        momentum: 0,
    };

    /// The cell's on-screen color as [red, green, blue, alpha].
    fn color(self) -> [u8; 4] {
        let [r, g, b] = self.material.color();
        // `saturating_sub` stops at 0 instead of wrapping around.
        [
            r.saturating_sub(self.shade),
            g.saturating_sub(self.shade),
            b.saturating_sub(self.shade),
            255,
        ]
    }
}

pub struct World {
    pub width: usize,
    pub height: usize,
    /// All cells in one flat list, row by row: cell (x, y) is at `y * width + x`.
    /// `Vec<T>` is Rust's growable array, like a TypeScript `T[]`.
    cells: Vec<Cell>,
    /// The chunks, also row by row: chunk (cx, cy) is at `cy * chunks_x + cx`.
    chunks: Vec<Chunk>,
    chunks_x: usize,
    /// Counts simulation steps. Also decides the scan direction.
    step: u32,
}

impl World {
    pub fn new(width: usize, height: usize) -> World {
        // Round up, so a world that isn't a multiple of CHUNK_SIZE gets a
        // smaller chunk at the edge instead of losing cells.
        let chunks_x = width.div_ceil(CHUNK_SIZE as usize);
        let chunks_y = height.div_ceil(CHUNK_SIZE as usize);
        let fresh_chunk = Chunk {
            needs_redraw: true, // draw everything once at the start
            ..Default::default()
        };
        World {
            width,
            height,
            cells: vec![Cell::EMPTY; width * height],
            chunks: vec![fresh_chunk; chunks_x * chunks_y],
            chunks_x,
            step: 0,
        }
    }

    /// Coordinates are `i32` (not `usize`) so that "one to the left of x = 0"
    /// is simply -1, which we can then reject as out of bounds.
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }

    /// Converts (x, y) into a position in `cells`. Only call with in-bounds coordinates.
    fn index(&self, x: i32, y: i32) -> usize {
        y as usize * self.width + x as usize
    }

    /// The material at (x, y), or `None` outside the world.
    /// `Option<T>` is Rust's "maybe a value": either `Some(value)` or `None`
    /// (Rust has no null, so the compiler makes us handle the missing case).
    pub fn get(&self, x: i32, y: i32) -> Option<Material> {
        if self.in_bounds(x, y) {
            Some(self.cells[self.index(x, y)].material)
        } else {
            None
        }
    }

    /// Puts a fresh cell of `material` at (x, y). Does nothing outside the
    /// world, or if the cell already holds that material.
    pub fn set(&mut self, x: i32, y: i32, material: Material) {
        if self.get(x, y).is_none_or(|current| current == material) {
            return;
        }
        let index = self.index(x, y);
        self.cells[index] = Cell {
            material,
            shade: gen_range(0, material.shade_range() + 1),
            last_moved: 0,
            velocity: 0.0,
            flow: random_direction() as i8,
            momentum: 0,
        };
        self.wake_around(x, y);
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::EMPTY);
        for chunk in &mut self.chunks {
            chunk.next = None;
            chunk.needs_redraw = true;
        }
    }

    /// The whole world as a rectangle.
    fn bounds(&self) -> CellRect {
        CellRect {
            min_x: 0,
            min_y: 0,
            max_x: self.width as i32 - 1,
            max_y: self.height as i32 - 1,
        }
    }

    /// The cells covered by chunk (chunk_x, chunk_y). Edge chunks may be
    /// cut off by the world's border.
    fn chunk_bounds(&self, chunk_x: usize, chunk_y: usize) -> CellRect {
        let full = CellRect {
            min_x: chunk_x as i32 * CHUNK_SIZE,
            min_y: chunk_y as i32 * CHUNK_SIZE,
            max_x: (chunk_x as i32 + 1) * CHUNK_SIZE - 1,
            max_y: (chunk_y as i32 + 1) * CHUNK_SIZE - 1,
        };
        // Every chunk overlaps the world, so `intersect` always finds something;
        // `unwrap()` takes the value out of the Option (it would crash on None).
        full.intersect(self.bounds()).unwrap()
    }

    /// Marks every cell in `area` to be simulated next step. The area may
    /// cross chunk borders (each touched chunk gets its part) and may stick
    /// out of the world (that part is ignored).
    fn wake_area(&mut self, area: CellRect) {
        // `let ... else`: unpack the value, or run the `else` block if there is none.
        let Some(area) = area.intersect(self.bounds()) else {
            return;
        };
        let size = CHUNK_SIZE as usize;
        for chunk_y in area.min_y as usize / size..=area.max_y as usize / size {
            for chunk_x in area.min_x as usize / size..=area.max_x as usize / size {
                let part = area.intersect(self.chunk_bounds(chunk_x, chunk_y)).unwrap();
                self.chunks[chunk_y * self.chunks_x + chunk_x].wake(part);
            }
        }
    }

    /// Wakes (x, y) and its 8 neighbors. Whether a cell can move depends only
    /// on its direct neighbors, so when a cell changes, those are the only
    /// cells that might now be able to move.
    fn wake_around(&mut self, x: i32, y: i32) {
        self.wake_area(CellRect {
            min_x: x - 1,
            min_y: y - 1,
            max_x: x + 1,
            max_y: y + 1,
        });
    }

    /// Advances the simulation by one step.
    pub fn update(&mut self) {
        self.step += 1;

        // This step simulates what changed during the last one.
        // `take()` moves the value out of `next` and leaves `None` behind.
        for chunk in &mut self.chunks {
            chunk.current = chunk.next.take();
        }

        // Alternate the horizontal scan direction every step. If we always
        // went left-to-right, sideways movement would favor one side.
        let left_to_right = self.step.is_multiple_of(2);

        // Go from the bottom row up, across the whole world: a grain that
        // falls lands in a row we've already handled, so it moves at most once
        // per step. In each row, we only visit the chunks whose rectangle
        // covers that row, and only the cells inside the rectangle.
        for y in (0..self.height as i32).rev() {
            let chunk_y = y as usize / CHUNK_SIZE as usize;
            for i in 0..self.chunks_x {
                let chunk_x = if left_to_right {
                    i
                } else {
                    self.chunks_x - 1 - i
                };
                let Some(rect) = self.chunks[chunk_y * self.chunks_x + chunk_x].current else {
                    continue; // this chunk is asleep
                };
                if y < rect.min_y || y > rect.max_y {
                    continue;
                }
                if left_to_right {
                    for x in rect.min_x..=rect.max_x {
                        self.update_cell(x, y);
                    }
                } else {
                    for x in (rect.min_x..=rect.max_x).rev() {
                        self.update_cell(x, y);
                    }
                }
            }
        }
    }

    fn update_cell(&mut self, x: i32, y: i32) {
        let cell = self.cells[self.index(x, y)];
        if cell.last_moved == self.step {
            return;
        }
        match cell.material {
            Material::Sand => self.update_sand(x, y),
            Material::Water => self.update_water(x, y),
            // `|` matches either one. These never move on their own.
            Material::Empty | Material::Stone => {}
        }
    }

    /// Sand: fall through the air, speeding up; once landed, slide
    /// diagonally down. Sinks slowly through water.
    fn update_sand(&mut self, x: i32, y: i32) {
        if self.get(x, y + 1) == Some(Material::Empty) {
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

    /// Like `try_move`, but moving into water only works now and then
    /// (SINK_CHANCE), so grains sink one by one instead of in rows.
    fn try_move_sand(&mut self, x: i32, y: i32, to_x: i32, to_y: i32) -> bool {
        let into_water = self.get(to_x, to_y) == Some(Material::Water);
        if into_water && self.can_move_to(x, y, to_x, to_y) && gen_range(0.0, 1.0) > SINK_CHANCE {
            // It could sink, just not this step. Stay awake to try again.
            self.wake_around(x, y);
            return false;
        }
        self.try_move(x, y, to_x, to_y)
    }

    /// Water: falls like sand. When it can't fall, it flows sideways toward
    /// lower spots. Landing hard makes it splash: it either bounces up or
    /// rushes sideways across the surface, which looks like waves.
    fn update_water(&mut self, x: i32, y: i32) {
        let index = self.index(x, y);
        if self.cells[index].velocity < 0.0 {
            self.rise(x, y);
            return;
        }
        if self.get(x, y + 1) == Some(Material::Empty) {
            self.fall(x, y);
            return;
        }

        let impact = self.cells[index].velocity;
        self.blocked(x, y);
        let landed = self.cells[index].velocity == 0.0;
        if landed && impact >= SPLASH_SPEED {
            let room_above = self.get(x, y - 1) == Some(Material::Empty);
            if room_above && gen_range(0.0, 1.0) < SPLASH_BOUNCE_CHANCE {
                self.cells[index].velocity = -impact * SPLASH_BOUNCE;
                self.wake_around(x, y);
                return;
            }
            self.cells[index].momentum = (impact * IMPACT_MOMENTUM) as u8;
        }

        let flow = self.cells[index].flow as i32;
        if self.try_move(x, y, x + flow, y + 1) || self.try_move(x, y, x - flow, y + 1) {
            return;
        }
        if !self.flow_sideways(x, y) {
            self.level_out(x, y);
        }
    }

    /// A splash drop flying upward. Gravity slows it down until it starts
    /// falling again. The first cell of each step's move goes to the side,
    /// so drops fly outward in small arcs.
    fn rise(&mut self, x: i32, y: i32) {
        let index = self.index(x, y);
        let velocity = self.cells[index].velocity + GRAVITY;
        self.cells[index].velocity = velocity; // 0 or more: falls from next step
        let distance = (-velocity + gen_range(0.0, 1.0)) as i32;
        self.wake_around(x, y); // keep updating while in the air

        let mut side = self.cells[index].flow as i32;
        let (mut x, mut y) = (x, y);
        for _ in 0..distance {
            if self.get(x + side, y - 1) != Some(Material::Empty) {
                side = 0;
            }
            if self.get(x + side, y - 1) != Some(Material::Empty) {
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

    /// Free fall for the cell at (x, y), which has empty space below it.
    ///
    /// The cell speeds up by GRAVITY each step and then drops that many
    /// cells. The speed is rounded up or down at random (1.3 means "1 cell,
    /// sometimes 2"), so grains that start falling together soon drift
    /// apart instead of moving as one solid block.
    fn fall(&mut self, x: i32, y: i32) {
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
        let (mut x, mut y) = (x, y);
        for _ in 0..distance {
            if self.get(x, y + 1) != Some(Material::Empty) {
                // Hit something. The speed is kept until the next step, so
                // water can tell how hard it landed (and splash).
                return;
            }
            if drift != 0 && self.get(x + drift, y + 1) != Some(Material::Empty) {
                drift = 0; // no room to drift, go straight
            }
            self.try_move(x, y, x + drift, y + 1);
            x += drift;
            y += 1;
            drift = 0;
        }
    }

    /// Called when the cell at (x, y) can't fall freely because something
    /// is right below it. If that something is itself falling, this cell is
    /// falling too, just held up for a moment: it keeps speeding up, so a
    /// falling clump stays together. Otherwise it has landed and stops.
    fn blocked(&mut self, x: i32, y: i32) {
        let below_is_falling =
            self.in_bounds(x, y + 1) && self.cells[self.index(x, y + 1)].velocity > 0.0;
        let index = self.index(x, y);
        self.cells[index].velocity = if below_is_falling {
            (self.cells[index].velocity + GRAVITY).min(MAX_FALL_SPEED)
        } else {
            0.0
        };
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
        let flow = self.cells[self.index(x, y)].flow as i32;
        let Some(out) = [flow, -flow]
            .into_iter()
            .find(|&dir| self.get(x + dir, y) == Some(Material::Empty))
        else {
            return; // not at an edge
        };

        // Climb inward (away from the empty spot) and up through the water,
        // and move the top cell out. Repeat a few times, each time from the
        // new edge, so big piles spread quickly.
        let inward = -out;
        let mut edge_x = x;
        for _ in 0..LEVEL_MOVES_PER_STEP {
            if self.get(edge_x + out, y) != Some(Material::Empty) {
                return;
            }
            let (mut top_x, mut top_y) = (edge_x, y);
            let mut steps = 0;
            while steps < PRESSURE_REACH {
                steps += 1;
                if self.get(top_x, top_y - 1) == Some(Material::Water) {
                    top_y -= 1; // water above: go up
                } else if self.get(top_x + inward, top_y) == Some(Material::Water) {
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

    /// Could the cell at (x, y) move to (to_x, to_y)?
    fn can_move_to(&self, x: i32, y: i32, to_x: i32, to_y: i32) -> bool {
        if !self.in_bounds(to_x, to_y) {
            return false; // outside the world counts as a wall
        }
        let mover = self.cells[self.index(x, y)].material;
        let target = self.cells[self.index(to_x, to_y)];
        // Something that was already pushed this step can't be pushed again.
        // Without this, a falling column of sand passes the same drop of water
        // up from grain to grain, and it shoots out of the top in one step.
        let already_pushed = target.material != Material::Empty && target.last_moved == self.step;
        mover.can_displace(target.material) && !already_pushed
    }

    /// Moves the cell at (x, y) to (to_x, to_y) if allowed. Returns true if it moved.
    ///
    /// If the target holds water, the water has to go somewhere: it splashes
    /// into an empty neighbor if there is one, otherwise it trades places
    /// with the mover (so sand sinking through a pool pushes water up).
    fn try_move(&mut self, x: i32, y: i32, to_x: i32, to_y: i32) -> bool {
        if !self.can_move_to(x, y, to_x, to_y) {
            return false;
        }
        // `&& let Some(..) = ...` = "and a splash spot was found; call it (side_x, side_y)".
        if self.get(to_x, to_y) != Some(Material::Empty)
            && let Some((side_x, side_y)) = self.find_splash_spot(x, y, to_x, to_y)
        {
            // Water moves into the empty spot; the empty cell is now at the target.
            self.swap_cells((to_x, to_y), (side_x, side_y));
        }
        let mover = self.cells[self.index(x, y)].material;
        self.swap_cells((x, y), (to_x, to_y));

        if mover == Material::Water {
            self.wake_surface(y);
        }
        true
    }

    /// Called when water leaves a cell in row `y`. That can open up a lower spot, or
    /// clear the way to one, for water anywhere along the surface (see
    /// `look_sideways`). So this wakes the whole row and the row above, not
    /// just the neighbors, or that water may sleep through it. (Water only
    /// moves into empty cells, so this happens only at the surface.)
    fn wake_surface(&mut self, y: i32) {
        self.wake_area(CellRect {
            min_x: 0,
            min_y: y - 1,
            max_x: self.width as i32 - 1,
            max_y: y,
        });
    }

    /// Swaps two cells, marks both as moved this step, and wakes the cells
    /// around both spots for the next step.
    fn swap_cells(&mut self, (ax, ay): (i32, i32), (bx, by): (i32, i32)) {
        let a = self.index(ax, ay);
        let b = self.index(bx, by);
        self.cells.swap(a, b);
        self.cells[a].last_moved = self.step;
        self.cells[b].last_moved = self.step;
        self.wake_around(ax, ay);
        self.wake_around(bx, by);
    }

    /// Finds an empty cell next to the target (same row) or next to the
    /// mover's old spot (the row above, for a falling grain) where displaced
    /// water can go. Sides are tried in random order so splashes are even.
    fn find_splash_spot(&self, x: i32, y: i32, to_x: i32, to_y: i32) -> Option<(i32, i32)> {
        let dir = random_direction();
        let candidates = [
            (to_x + dir, to_y),
            (to_x - dir, to_y),
            (x + dir, y),
            (x - dir, y),
        ];
        // `find` returns the first candidate that matches, or None.
        candidates
            .into_iter()
            .find(|&(cx, cy)| self.get(cx, cy) == Some(Material::Empty))
    }

    /// The rectangles that were simulated in the last step (for the debug view).
    pub fn active_rects(&self) -> Vec<CellRect> {
        // `filter_map` keeps only the `Some` values and unwraps them.
        self.chunks
            .iter()
            .filter_map(|chunk| chunk.current)
            .collect()
    }

    /// Updates `image` (which must be width x height) with the cells that
    /// changed since the last call. Unchanged chunks are skipped.
    pub fn draw_to_image(&mut self, image: &mut Image) {
        let pixels = image.get_image_data_mut();
        for i in 0..self.chunks.len() {
            if !self.chunks[i].needs_redraw {
                continue;
            }
            self.chunks[i].needs_redraw = false;
            let bounds = self.chunk_bounds(i % self.chunks_x, i / self.chunks_x);
            for y in bounds.min_y..=bounds.max_y {
                for x in bounds.min_x..=bounds.max_x {
                    let index = self.index(x, y);
                    pixels[index] = self.cells[index].color();
                }
            }
        }
    }
}

/// -1 or +1, at random.
fn random_direction() -> i32 {
    if gen_range(0, 2) == 0 { -1 } else { 1 }
}

// Tests live next to the code. `cargo test` compiles and runs everything
// marked `#[test]`; `#[cfg(test)]` leaves this module out of normal builds.
#[cfg(test)]
mod tests {
    use super::*;

    fn run(world: &mut World, steps: usize) {
        for _ in 0..steps {
            world.update();
        }
    }

    fn count(world: &World, material: Material) -> usize {
        world
            .cells
            .iter()
            .filter(|c| c.material == material)
            .count()
    }

    /// Runs steps until `done` returns true, for things that happen at a
    /// random moment (like a grain sinking). Fails after `max_steps`.
    fn run_until(world: &mut World, max_steps: usize, done: impl Fn(&World) -> bool) {
        for _ in 0..max_steps {
            world.update();
            if done(world) {
                return;
            }
        }
        panic!("didn't happen within {max_steps} steps");
    }

    /// The y coordinates of all cells of `material`.
    fn rows_of(world: &World, material: Material) -> Vec<i32> {
        let mut rows = Vec::new();
        for y in 0..world.height as i32 {
            for x in 0..world.width as i32 {
                if world.get(x, y) == Some(material) {
                    rows.push(y);
                }
            }
        }
        rows
    }

    /// True if the grain at (x, y) can't move anymore: the cell below and
    /// both diagonals below are full (or outside the world).
    fn is_stable(world: &World, x: i32, y: i32) -> bool {
        [(x, y + 1), (x - 1, y + 1), (x + 1, y + 1)]
            .iter()
            .all(|&(bx, by)| world.get(bx, by) != Some(Material::Empty))
    }

    #[test]
    fn sand_falls_to_the_floor() {
        let mut world = World::new(5, 10);
        world.set(2, 0, Material::Sand);
        run(&mut world, 30);
        assert_eq!(rows_of(&world, Material::Sand), vec![9]);
    }

    #[test]
    fn sand_rests_on_stone() {
        let mut world = World::new(5, 10);
        for x in 0..5 {
            world.set(x, 5, Material::Stone);
        }
        world.set(2, 0, Material::Sand);
        run(&mut world, 30);
        assert_eq!(rows_of(&world, Material::Sand), vec![4]);
        assert_eq!(count(&world, Material::Stone), 5);
    }

    #[test]
    fn falling_sand_accelerates() {
        let mut world = World::new(3, 600);
        world.set(1, 0, Material::Sand);
        run(&mut world, 10);
        let early = rows_of(&world, Material::Sand)[0];
        run(&mut world, 10);
        let later = rows_of(&world, Material::Sand)[0] - early;
        assert!(later > early, "fell {early} cells, then {later}");
    }

    #[test]
    fn falling_block_breaks_apart() {
        // A painted 10x10 block of sand shouldn't fall as one solid shape.
        let mut world = World::new(64, 300);
        for y in 0..10 {
            for x in 27..37 {
                world.set(x, y, Material::Sand);
            }
        }
        run(&mut world, 30); // still in the air
        let rows = rows_of(&world, Material::Sand);
        let height = rows.iter().max().unwrap() - rows.iter().min().unwrap() + 1;
        assert!(height > 10, "block is still {height} rows tall");
    }

    #[test]
    fn sand_settles_into_a_stable_pile() {
        let mut world = World::new(9, 6);
        for y in 0..4 {
            world.set(4, y, Material::Sand);
        }
        run(&mut world, 100);
        assert_eq!(count(&world, Material::Sand), 4);
        for y in 0..6 {
            for x in 0..9 {
                if world.get(x, y) == Some(Material::Sand) {
                    assert!(
                        is_stable(&world, x, y),
                        "grain at ({x}, {y}) can still move"
                    );
                }
            }
        }
    }

    #[test]
    fn sand_sinks_through_water() {
        let mut world = World::new(1, 4);
        world.set(0, 0, Material::Sand);
        world.set(0, 2, Material::Water);
        world.set(0, 3, Material::Water);
        run_until(&mut world, 1000, |w| w.get(0, 3) == Some(Material::Sand));
        assert_eq!(count(&world, Material::Water), 2);
    }

    #[test]
    fn sand_sinks_one_grain_at_a_time() {
        // A full row of sand on deep water: the grains should sink at
        // different speeds, not as one row.
        let mut world = World::new(32, 40);
        for x in 0..32 {
            world.set(x, 9, Material::Sand);
            for y in 10..40 {
                world.set(x, y, Material::Water);
            }
        }
        run(&mut world, 15);
        let mut rows = rows_of(&world, Material::Sand);
        rows.dedup(); // `rows` is sorted, so this leaves each row once
        assert!(rows.len() > 3, "sand is in only {} rows", rows.len());
    }

    #[test]
    fn displaced_water_rises_only_one_cell_per_step() {
        // A 1-wide shaft: 5 grains of sand resting on one drop of water,
        // which rests on stone. No room to splash sideways.
        let mut world = World::new(1, 7);
        for y in 0..5 {
            world.set(0, y, Material::Sand);
        }
        world.set(0, 5, Material::Water);
        world.set(0, 6, Material::Stone);
        // Wait for the step in which the bottom grain sinks...
        run_until(&mut world, 1000, |w| w.get(0, 5) == Some(Material::Sand));
        // ...then the water has moved up one cell, not to the top.
        assert_eq!(world.get(0, 4), Some(Material::Water));
        assert_eq!(world.get(0, 0), Some(Material::Sand));
    }

    #[test]
    fn water_splashes_sideways_when_there_is_room() {
        // . S .     S = sand falling onto W = water in a 1-wide dip in stone.
        // # W #     The water should splash up beside the sand, not into
        //           the spot the sand just left.
        let mut world = World::new(3, 2);
        world.set(1, 0, Material::Sand);
        world.set(0, 1, Material::Stone);
        world.set(1, 1, Material::Water);
        world.set(2, 1, Material::Stone);
        run_until(&mut world, 1000, |w| w.get(1, 1) == Some(Material::Sand));
        assert_eq!(world.get(1, 0), Some(Material::Empty));
        let water_beside = [world.get(0, 0), world.get(2, 0)]
            .iter()
            .filter(|&&m| m == Some(Material::Water))
            .count();
        assert_eq!(water_beside, 1);
    }

    #[test]
    fn water_spreads_flat() {
        // A 10-tall column of water in a 10-wide box should level out
        // into the bottom row.
        let mut world = World::new(10, 10);
        for y in 0..10 {
            world.set(0, y, Material::Water);
        }
        run(&mut world, 300);
        for x in 0..10 {
            assert_eq!(world.get(x, 9), Some(Material::Water), "column {x}");
        }
        assert_eq!(count(&world, Material::Water), 10);
    }

    /// The difference between the highest and lowest water level, over
    /// all columns. 0 = perfectly flat.
    fn water_level_difference(world: &World) -> usize {
        let heights: Vec<usize> = (0..world.width as i32)
            .map(|x| {
                (0..world.height as i32)
                    .filter(|&y| world.get(x, y) == Some(Material::Water))
                    .count()
            })
            .collect();
        heights.iter().max().unwrap() - heights.iter().min().unwrap()
    }

    #[test]
    fn dropped_water_levels_out_and_settles() {
        // A 20x30 block of water dropped into a shallow pool.
        let mut world = World::new(120, 120);
        for x in 0..120 {
            for y in 110..120 {
                world.set(x, y, Material::Water);
            }
        }
        for x in 50..70 {
            for y in 10..40 {
                world.set(x, y, Material::Water);
            }
        }
        run(&mut world, 1000);
        assert!(water_level_difference(&world) <= 1);
        assert!(world.active_rects().is_empty(), "water is still moving");
    }

    #[test]
    fn a_single_drop_comes_to_rest() {
        // A drop on a flat floor has nowhere lower to go, so it should stop
        // instead of wandering around forever.
        let mut world = World::new(100, 50);
        world.set(50, 10, Material::Water);
        run(&mut world, 300);
        assert!(world.active_rects().is_empty(), "the drop is still moving");
        assert_eq!(rows_of(&world, Material::Water), vec![49]);
    }

    #[test]
    fn hard_landing_water_sometimes_splashes_up() {
        // Drop many single drops from high up onto the floor. Some of them
        // should bounce: they'd have negative velocity (flying upward).
        let mut world = World::new(400, 200);
        for x in (0..400).step_by(4) {
            world.set(x, 0, Material::Water);
        }
        let mut saw_splash = false;
        for _ in 0..200 {
            world.update();
            saw_splash |= world.cells.iter().any(|c| c.velocity < 0.0);
        }
        assert!(saw_splash);
    }

    // ----- Chunks and dirty rectangles -----

    fn rect(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> CellRect {
        CellRect {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    #[test]
    fn painting_wakes_only_the_area_around_it() {
        let mut world = World::new(256, 64); // 4 chunks side by side
        world.set(10, 10, Material::Sand);
        run(&mut world, 1);
        assert_eq!(world.active_rects(), vec![rect(9, 9, 11, 11)]);
    }

    #[test]
    fn waking_crosses_chunk_borders() {
        // x = 64 is the first column of the second chunk, so its left
        // neighbor (x = 63) belongs to the first chunk.
        let mut world = World::new(256, 64);
        world.set(64, 10, Material::Stone);
        run(&mut world, 1);
        assert_eq!(
            world.active_rects(),
            vec![rect(63, 9, 63, 11), rect(64, 9, 65, 11)]
        );
    }

    #[test]
    fn settled_sand_goes_to_sleep() {
        let mut world = World::new(128, 128);
        for y in 0..20 {
            for x in 60..70 {
                world.set(x, y, Material::Sand);
            }
        }
        run(&mut world, 500);
        assert!(world.active_rects().is_empty());
        assert_eq!(count(&world, Material::Sand), 200);
    }

    #[test]
    fn sand_falls_through_several_chunks() {
        let mut world = World::new(4, 200); // 4 chunks stacked vertically
        world.set(1, 0, Material::Sand);
        run(&mut world, 250);
        assert_eq!(rows_of(&world, Material::Sand), vec![199]);
    }

    #[test]
    fn water_flows_across_chunk_borders() {
        // A block of water straddling the border between chunk 0 and 1
        // should spread out into a single layer on the floor.
        let mut world = World::new(130, 10);
        for y in 0..8 {
            for x in 60..70 {
                world.set(x, y, Material::Water);
            }
        }
        run(&mut world, 500);
        let bottom_row = (0..130)
            .filter(|&x| world.get(x, 9) == Some(Material::Water))
            .count();
        assert_eq!(bottom_row, 80);
    }
}
