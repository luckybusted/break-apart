//! Chunks and dirty rectangles: the bookkeeping that lets the simulation skip
//! the parts of the world where nothing is happening.
//!
//! The world is divided into square chunks. Each chunk remembers a rectangle
//! around the cells that changed recently ("dirty" cells). Only cells inside
//! those rectangles are simulated; a chunk with no rectangle is asleep.

/// Width and height of a chunk, in cells.
pub const CHUNK_SIZE: i32 = 64;

/// A rectangle of cells in world coordinates. Both corners are included,
/// so a rectangle with min == max is exactly one cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CellRect {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl CellRect {
    /// The overlap of two rectangles, or `None` if they don't overlap.
    pub fn intersect(self, other: CellRect) -> Option<CellRect> {
        let rect = CellRect {
            min_x: self.min_x.max(other.min_x),
            min_y: self.min_y.max(other.min_y),
            max_x: self.max_x.min(other.max_x),
            max_y: self.max_y.min(other.max_y),
        };
        if rect.min_x <= rect.max_x && rect.min_y <= rect.max_y {
            Some(rect)
        } else {
            None
        }
    }

    /// The smallest rectangle that contains both.
    pub fn union(self, other: CellRect) -> CellRect {
        CellRect {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    /// True if (x, y) is inside the rectangle.
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }

    pub fn width(self) -> i32 {
        self.max_x - self.min_x + 1
    }

    pub fn height(self) -> i32 {
        self.max_y - self.min_y + 1
    }
}

/// `Default` lets us create an empty chunk with `Chunk::default()`:
/// both rectangles `None`, `needs_redraw` false.
#[derive(Clone, Copy, Default)]
pub struct Chunk {
    /// The cells to simulate in the step that is running now.
    pub current: Option<CellRect>,
    /// The cells to simulate in the next step. Every change in the world
    /// grows this; at the start of each step it becomes `current`.
    pub next: Option<CellRect>,
    /// Something in this chunk changed since it was last drawn.
    pub needs_redraw: bool,
}

impl Chunk {
    /// Marks `area` (which must lie inside this chunk) as needing simulation
    /// next step.
    pub fn wake(&mut self, area: CellRect) {
        // `Option::map_or` = "if Some(r), use union(r, area); if None, use area".
        self.next = Some(self.next.map_or(area, |r| r.union(area)));
        self.needs_redraw = true;
    }
}
