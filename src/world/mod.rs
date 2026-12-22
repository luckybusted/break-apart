//! The cell grid and the falling-sand simulation.

use macroquad::prelude::{Image, Vec2};
use macroquad::rand::gen_range;

use crate::chunk::{CHUNK_SIZE, CellRect, Chunk};
use crate::material::Material;
use crate::objects::Object;
use crate::pattern;
use crate::sound::Noises;

// The simulation rules, one file per topic (in the world/ folder).
mod falling;
mod fire;
mod gas;
mod liquid;
mod look;
mod sand;

/// One pixel of the world.
#[derive(Clone, Copy)]
pub struct Cell {
    pub material: Material,
    /// Which of its material's 6 colors it has, 0 (darkest) to 5. Comes
    /// from the material's pattern when the cell is created (see pattern.rs)
    /// and travels with the cell, so a falling plank keeps its grain.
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
    /// Fire, embers, smoke and steam: how many more steps until it burns
    /// out or fades away.
    life: u16,
    /// Which loose object (see bodies.rs) this cell is part of, or 0 if it
    /// belongs to the static world.
    pub body: u32,
}

impl Cell {
    pub const EMPTY: Cell = Cell {
        material: Material::Empty,
        shade: 0,
        last_moved: 0,
        velocity: 0.0,
        flow: 1,
        momentum: 0,
        life: 0,
        body: 0,
    };

    /// A fresh cell of `material` for the spot (x, y), with its shade from
    /// the material's pattern and a random lifetime.
    fn new(material: Material, x: i32, y: i32) -> Cell {
        Cell {
            material,
            shade: pattern::shade_at(material, x, y),
            last_moved: 0,
            velocity: 0.0,
            flow: random_direction() as i8,
            momentum: 0,
            life: material.random_life(),
            body: 0,
        }
    }

    /// A fresh cell with a chosen shade (for the objects' pictures).
    pub fn with_shade(material: Material, shade: u8) -> Cell {
        Cell {
            shade,
            ..Cell::new(material, 0, 0)
        }
    }

    /// Part of the static world's solid ground: something loose objects
    /// collide with. (Cells of loose objects don't count.)
    pub fn is_static_solid(self) -> bool {
        self.material.is_solid() && self.body == 0
    }

    /// Part of a static structure (see `Material::STRUCTURE`): not part of
    /// a loose object.
    pub fn is_static_structure(self) -> bool {
        self.material.is_structure() && self.body == 0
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
    /// Per chunk: goes up by one whenever a cell in the chunk turns solid or
    /// stops being solid. The loose objects' physics uses it to know when
    /// to rebuild the shape of the ground (see bodies.rs).
    solid_versions: Vec<u32>,
    /// Cells of static structure (stone, wood, earth) that were destroyed since
    /// bodies.rs last looked. It checks whether that cut a piece off.
    pub removed_structure: Vec<(i32, i32)>,
    /// Bullets that hit loose objects since bodies.rs last looked: which
    /// object, where, and how hard (so it can push the object).
    pub body_hits: Vec<BodyHit>,
    /// Explosions about to happen (see explosions.rs).
    pub fuses: Vec<Fuse>,
    /// Explosions that just happened. main.rs lets them push loose objects
    /// and the player, and shakes the camera.
    pub blasts: Vec<Blast>,
    /// Objects placed since bodies.rs last looked (it makes them real), and
    /// where their top left corner goes.
    pub new_objects: Vec<(Object, i32, i32)>,
    /// What made a noise since the last time main.rs listened.
    pub noises: Noises,
    /// The cells the player takes up, if there is a player. Liquids can't
    /// flow into them (the player pushes liquid aside, see player.rs).
    player_area: Option<CellRect>,
}

/// A bullet hitting a loose object, or the player pushing on one.
/// `impulse` is in rapier's units: mass (water = 1 per cell) times cells
/// per second.
pub struct BodyHit {
    pub body: u32,
    pub point: Vec2,
    pub impulse: Vec2,
}

/// An explosion: its middle, and how far it reaches through air (in cells).
#[derive(Clone, Copy, Debug)]
pub struct Blast {
    pub pos: Vec2,
    pub radius: f32,
}

/// An explosion that happens in this many steps.
pub struct Fuse {
    pub blast: Blast,
    pub steps: u32,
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
            solid_versions: vec![0; chunks_x * chunks_y],
            removed_structure: Vec::new(),
            body_hits: Vec::new(),
            fuses: Vec::new(),
            blasts: Vec::new(),
            new_objects: Vec::new(),
            noises: Noises::default(),
            player_area: None,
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
        self.replace(x, y, Cell::new(material, x, y));
    }

    /// Writes `new` into (x, y), and keeps track of what that changes.
    fn replace(&mut self, x: i32, y: i32, new: Cell) {
        let index = self.index(x, y);
        let old = self.cells[index];
        if old.is_static_structure() && !new.is_static_structure() {
            self.removed_structure.push((x, y));
        }
        self.write(x, y, new);
    }

    /// Writes `new` into (x, y) and wakes its neighbors. Unlike `replace`,
    /// destroying structure here doesn't count as a cut (bodies.rs uses
    /// this when it lifts cells out of the grid on purpose).
    fn write(&mut self, x: i32, y: i32, new: Cell) {
        let index = self.index(x, y);
        let old = self.cells[index];
        if old.is_static_solid() != new.is_static_solid() {
            self.solid_changed(x, y);
        }
        self.cells[index] = new;
        self.wake_around(x, y);
    }

    /// Counts a change of solid ground in the chunk holding (x, y).
    fn solid_changed(&mut self, x: i32, y: i32) {
        let size = CHUNK_SIZE as usize;
        let chunk = (y as usize / size) * self.chunks_x + x as usize / size;
        self.solid_versions[chunk] += 1;
    }

    /// The whole cell at (x, y), or `None` outside the world.
    pub fn cell(&self, x: i32, y: i32) -> Option<Cell> {
        if self.in_bounds(x, y) {
            Some(self.cells[self.index(x, y)])
        } else {
            None
        }
    }

    /// Puts a whole cell (for example one of a loose object) at (x, y).
    pub fn put_cell(&mut self, x: i32, y: i32, cell: Cell) {
        if self.in_bounds(x, y) {
            self.write(x, y, cell);
        }
    }

    /// Takes the cell out of (x, y), leaving empty space, and returns it.
    pub fn take_cell(&mut self, x: i32, y: i32) -> Cell {
        let cell = self.cells[self.index(x, y)];
        self.write(x, y, Cell::EMPTY);
        cell
    }

    /// See `solid_versions`.
    pub fn solid_version(&self, chunk_x: usize, chunk_y: usize) -> u32 {
        self.solid_versions[chunk_y * self.chunks_x + chunk_x]
    }

    /// How many chunks the world has across and down.
    pub fn chunk_count(&self) -> (usize, usize) {
        (self.chunks_x, self.chunks.len() / self.chunks_x)
    }

    /// Turns the cell at (x, y) into a fresh cell of `material`, during a
    /// step (for example wood catching fire). It counts as already moved, so
    /// it isn't updated a second time in the same step.
    fn transform(&mut self, x: i32, y: i32, material: Material) {
        let old = self.cells[self.index(x, y)];
        let mut new = Cell {
            last_moved: self.step,
            ..Cell::new(material, x, y)
        };
        // Wood that catches fire (or is put out) keeps its grain, and stays
        // part of its loose object.
        if old.material.is_structure() && material.is_structure() {
            new.body = old.body;
            new.shade = old.shade;
        }
        self.replace(x, y, new);
    }

    /// Like `set`, but with a chosen shade instead of the one from the
    /// material's usual pattern. The maps use it for brick walls and for
    /// planks that stand upright.
    pub fn set_shaded(&mut self, x: i32, y: i32, material: Material, shade: u8) {
        if self.in_bounds(x, y) {
            let new = Cell {
                shade,
                ..Cell::new(material, x, y)
            };
            self.replace(x, y, new);
        }
    }

    /// Puts a fresh cell of `material` at (x, y), but only into empty space
    /// or a gas (so a water drop landing on stone doesn't replace the stone).
    /// Returns true if it was placed.
    pub fn place(&mut self, x: i32, y: i32, material: Material) -> bool {
        if !self.is_open(x, y) {
            return false;
        }
        self.set(x, y, material);
        true
    }

    /// Is there room for `object` with its top left corner at (left, top)?
    pub fn has_room_for(&self, object: Object, left: i32, top: i32) -> bool {
        object
            .cells()
            .into_iter()
            .all(|(x, y, _)| self.is_open(left + x, top + y))
    }

    /// Places `object` with its top left corner at (left, top), if there's
    /// room. It appears in the next step of `Bodies::update`. Returns true
    /// if it was placed.
    pub fn place_object(&mut self, object: Object, left: i32, top: i32) -> bool {
        let has_room = self.has_room_for(object, left, top);
        if has_room {
            self.new_objects.push((object, left, top));
        }
        has_room
    }

    /// True if (x, y) is empty space or a gas: something falling passes
    /// straight through it.
    pub fn is_open(&self, x: i32, y: i32) -> bool {
        self.get(x, y)
            .is_some_and(|m| m == Material::Empty || m.is_gas())
    }

    /// Like `is_open`, for `mover` (the material that wants to move there).
    /// Liquids also can't enter the player's space.
    fn is_open_for(&self, mover: Material, x: i32, y: i32) -> bool {
        self.is_open(x, y) && !(mover.is_liquid() && self.in_player_area(x, y))
    }

    fn in_player_area(&self, x: i32, y: i32) -> bool {
        self.player_area.is_some_and(|area| area.contains(x, y))
    }

    /// Tells the world which cells the player takes up (`None`: no player).
    pub fn set_player_area(&mut self, area: Option<CellRect>) {
        if area == self.player_area {
            return;
        }
        // Liquid around both the old and the new place may move now:
        // into the space the player left, or out of the way.
        for changed in [self.player_area, area].into_iter().flatten() {
            self.wake_area(CellRect {
                min_x: changed.min_x - 1,
                min_y: changed.min_y - 1,
                max_x: changed.max_x + 1,
                max_y: changed.max_y + 1,
            });
        }
        self.player_area = area;
    }

    pub fn clear(&mut self) {
        self.cells.fill(Cell::EMPTY);
        self.removed_structure.clear();
        self.body_hits.clear();
        self.fuses.clear();
        self.blasts.clear();
        self.new_objects.clear();
        self.noises.clear();
        self.player_area = None;
        for version in &mut self.solid_versions {
            *version += 1;
        }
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
            // `|` matches either one.
            Material::Water | Material::Oil => self.update_liquid(x, y),
            Material::Fire => self.update_fire(x, y),
            Material::Ember => self.update_ember(x, y),
            Material::Smoke | Material::Steam => self.update_gas(x, y),
            // These never change on their own.
            Material::Empty
            | Material::Stone
            | Material::Wood
            | Material::Earth
            | Material::Grass
            | Material::Tnt
            | Material::Metal => {}
        }
    }

    /// Could the cell at (x, y) move to (to_x, to_y)?
    fn can_move_to(&self, x: i32, y: i32, to_x: i32, to_y: i32) -> bool {
        if !self.in_bounds(to_x, to_y) {
            return false; // outside the world counts as a wall
        }
        let mover = self.cells[self.index(x, y)].material;
        let target = self.cells[self.index(to_x, to_y)];
        if mover.is_liquid() && self.in_player_area(to_x, to_y) {
            return false; // the player is in the way
        }
        // Something that was already pushed this step can't be pushed again.
        // Without this, a falling column of sand passes the same drop of water
        // up from grain to grain, and it shoots out of the top in one step.
        // (Empty space and gases offer no resistance, so they don't count.)
        let offers_resistance = target.material != Material::Empty && !target.material.is_gas();
        let already_pushed = offers_resistance && target.last_moved == self.step;
        mover.can_displace(target.material) && !already_pushed
    }

    /// Moves the cell at (x, y) to (to_x, to_y) if allowed. Returns true if it moved.
    ///
    /// Whatever was at the target trades places with the mover (so a bubble
    /// of smoke rising through water pulls the water down behind it). A
    /// liquid that something sinks into splashes into an empty neighbor
    /// instead, if there is one.
    fn try_move(&mut self, x: i32, y: i32, to_x: i32, to_y: i32) -> bool {
        if !self.can_move_to(x, y, to_x, to_y) {
            return false;
        }
        let mover = self.cells[self.index(x, y)].material;
        let target = self.cells[self.index(to_x, to_y)].material;
        // `&& let Some(..) = ...` = "and a splash spot was found; call it (side_x, side_y)".
        if target.is_liquid()
            && mover.sinks_into(target)
            && let Some((side_x, side_y)) = self.find_splash_spot(x, y, to_x, to_y)
        {
            // The liquid moves into the empty spot; the target is now empty.
            self.swap_cells((to_x, to_y), (side_x, side_y));
        }
        self.swap_cells((x, y), (to_x, to_y));

        if mover.is_liquid() {
            self.wake_surface(y);
        }
        true
    }

    /// Swaps two cells, marks both as moved this step, and wakes the cells
    /// around both spots for the next step.
    fn swap_cells(&mut self, (ax, ay): (i32, i32), (bx, by): (i32, i32)) {
        let a = self.index(ax, ay);
        let b = self.index(bx, by);
        if self.cells[a].is_static_solid() != self.cells[b].is_static_solid() {
            self.solid_changed(ax, ay);
            self.solid_changed(bx, by);
        }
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
        candidates.into_iter().find(|&(cx, cy)| {
            self.get(cx, cy) == Some(Material::Empty) && !self.in_player_area(cx, cy)
        })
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
                    pixels[index] = self.color_at(x, y);
                }
            }
        }
    }
}

/// -1 or +1, at random.
fn random_direction() -> i32 {
    if gen_range(0, 2) == 0 { -1 } else { 1 }
}

// Tests live next to the code, in world/tests.rs. `cargo test` runs
// everything marked `#[test]`; `#[cfg(test)]` leaves them out of normal builds.
#[cfg(test)]
mod tests;
