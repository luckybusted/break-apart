//! The cell grid and the falling-sand simulation.

use macroquad::prelude::Image;
use macroquad::rand::gen_range;

use crate::material::Material;

/// How many cells water can slide sideways in one step.
/// Higher = water levels out faster.
const WATER_SPREAD: i32 = 4;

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
}

impl Cell {
    const EMPTY: Cell = Cell {
        material: Material::Empty,
        shade: 0,
        last_moved: 0,
    };
}

pub struct World {
    pub width: usize,
    pub height: usize,
    /// All cells in one flat list, row by row: cell (x, y) is at `y * width + x`.
    /// `Vec<T>` is Rust's growable array, like a TypeScript `T[]`.
    cells: Vec<Cell>,
    /// Counts simulation steps. Also decides the scan direction.
    step: u32,
}

impl World {
    pub fn new(width: usize, height: usize) -> World {
        World {
            width,
            height,
            cells: vec![Cell::EMPTY; width * height],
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

    /// Puts a fresh cell of `material` at (x, y). Does nothing outside the world.
    pub fn set(&mut self, x: i32, y: i32, material: Material) {
        if !self.in_bounds(x, y) {
            return;
        }
        let index = self.index(x, y);
        self.cells[index] = Cell {
            material,
            shade: gen_range(0, material.shade_range() + 1),
            last_moved: 0,
        };
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::EMPTY);
    }

    /// Advances the simulation by one step.
    pub fn update(&mut self) {
        self.step += 1;

        // Alternate the horizontal scan direction every step. If we always
        // went left-to-right, sideways movement would favor one side.
        let left_to_right = self.step.is_multiple_of(2);

        // Go from the bottom row up. A grain that falls lands in a row we've
        // already handled, so it moves at most once per step, and grains in a
        // falling pile don't block each other.
        for y in (0..self.height as i32).rev() {
            for i in 0..self.width as i32 {
                let x = if left_to_right { i } else { self.width as i32 - 1 - i };
                self.update_cell(x, y);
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

    /// Sand: fall straight down; if blocked, slide diagonally down.
    fn update_sand(&mut self, x: i32, y: i32) {
        if self.try_move(x, y, x, y + 1) {
            return;
        }
        // Try the two diagonals in random order, so piles grow evenly.
        let dir = random_direction();
        if self.try_move(x, y, x + dir, y + 1) {
            return;
        }
        self.try_move(x, y, x - dir, y + 1);
    }

    /// Water: like sand, but when it can't go down at all it flows sideways.
    fn update_water(&mut self, x: i32, y: i32) {
        if self.try_move(x, y, x, y + 1) {
            return;
        }
        let dir = random_direction();
        if self.try_move(x, y, x + dir, y + 1) || self.try_move(x, y, x - dir, y + 1) {
            return;
        }
        if !self.flow_sideways(x, y, dir) {
            self.flow_sideways(x, y, -dir);
        }
    }

    /// Slides the water at (x, y) up to WATER_SPREAD cells in direction `dir`
    /// (-1 = left, +1 = right). Stops early above a gap, so the water falls
    /// into the gap next step instead of skipping over it.
    /// Returns true if it moved.
    fn flow_sideways(&mut self, x: i32, y: i32, dir: i32) -> bool {
        let mut distance = 0;
        while distance < WATER_SPREAD && self.can_move_to(x, y, x + dir * (distance + 1), y) {
            distance += 1;
            if self.can_move_to(x, y, x + dir * distance, y + 1) {
                break;
            }
        }
        distance > 0 && self.try_move(x, y, x + dir * distance, y)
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
        let from = self.index(x, y);
        let to = self.index(to_x, to_y);

        // `&& let Some(side) = ...` = "and a splash spot was found; call it `side`".
        if self.cells[to].material != Material::Empty
            && let Some(side) = self.find_splash_spot(x, y, to_x, to_y)
        {
            // Water moves into the empty spot; the empty cell is now at `to`.
            self.cells.swap(to, side);
            self.cells[side].last_moved = self.step;
        }

        self.cells.swap(from, to);
        self.cells[from].last_moved = self.step;
        self.cells[to].last_moved = self.step;
        true
    }

    /// Finds an empty cell next to the target (same row) or next to the
    /// mover's old spot (the row above, for a falling grain) where displaced
    /// water can go. Sides are tried in random order so splashes are even.
    fn find_splash_spot(&self, x: i32, y: i32, to_x: i32, to_y: i32) -> Option<usize> {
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
            .map(|(cx, cy)| self.index(cx, cy))
    }

    /// Writes one pixel per cell into `image` (which must be width x height).
    pub fn draw_to_image(&self, image: &mut Image) {
        let pixels = image.get_image_data_mut();
        // `zip` walks two lists side by side, like iterating both with one index.
        for (pixel, cell) in pixels.iter_mut().zip(&self.cells) {
            let [r, g, b] = cell.material.color();
            // `saturating_sub` stops at 0 instead of wrapping around.
            *pixel = [
                r.saturating_sub(cell.shade),
                g.saturating_sub(cell.shade),
                b.saturating_sub(cell.shade),
                255,
            ];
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
        world.cells.iter().filter(|c| c.material == material).count()
    }

    #[test]
    fn sand_falls_to_the_floor() {
        let mut world = World::new(5, 10);
        world.set(2, 0, Material::Sand);
        run(&mut world, 20);
        assert_eq!(world.get(2, 9), Some(Material::Sand));
        assert_eq!(count(&world, Material::Sand), 1);
    }

    #[test]
    fn sand_rests_on_stone() {
        let mut world = World::new(5, 10);
        world.set(2, 5, Material::Stone);
        world.set(2, 0, Material::Sand);
        // Surround the stone so the grain can't slide off diagonally.
        world.set(1, 5, Material::Stone);
        world.set(3, 5, Material::Stone);
        run(&mut world, 20);
        assert_eq!(world.get(2, 4), Some(Material::Sand));
        assert_eq!(world.get(2, 5), Some(Material::Stone));
    }

    #[test]
    fn stacked_sand_spreads_into_a_pile() {
        // A grain only stops when the cell below AND both diagonals are full,
        // so a column of 4 grains ends up as one on top of three.
        let mut world = World::new(5, 5);
        for y in 0..4 {
            world.set(2, y, Material::Sand);
        }
        run(&mut world, 30);
        let bottom_row = (0..5).filter(|&x| world.get(x, 4) == Some(Material::Sand)).count();
        assert_eq!(bottom_row, 3);
        assert_eq!(world.get(2, 3), Some(Material::Sand));
        assert_eq!(count(&world, Material::Sand), 4);
    }

    #[test]
    fn sand_sinks_through_water() {
        let mut world = World::new(1, 4);
        world.set(0, 0, Material::Sand);
        world.set(0, 2, Material::Water);
        world.set(0, 3, Material::Water);
        run(&mut world, 10);
        assert_eq!(world.get(0, 3), Some(Material::Sand));
        assert_eq!(count(&world, Material::Water), 2);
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
        run(&mut world, 1);
        // The bottom grain sank and the water moved up one cell, not to the top.
        assert_eq!(world.get(0, 5), Some(Material::Sand));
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
        run(&mut world, 1);
        assert_eq!(world.get(1, 1), Some(Material::Sand));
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
        run(&mut world, 200);
        for x in 0..10 {
            assert_eq!(world.get(x, 9), Some(Material::Water), "column {x}");
        }
        assert_eq!(count(&world, Material::Water), 10);
    }
}
