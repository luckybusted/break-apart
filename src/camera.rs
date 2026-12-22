//! The camera: which part of the world is on screen, and how big.

use macroquad::prelude::*;

/// Zoom levels, in real screen pixels per cell. Keeping these whole numbers
/// means every cell is exactly the same size on screen, so the pixel art
/// stays even. (On a Retina screen, one "point" that macroquad draws with
/// is 2 real pixels, so the scale used for drawing is half of this.)
const ZOOM_LEVELS: [f32; 8] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0];

/// The zoom level the game starts at (index into ZOOM_LEVELS).
const START_ZOOM: usize = 3;

/// How far the scroll wheel must turn to change the zoom by one level.
/// A mouse wheel notch is about 10; a trackpad sends many small amounts.
const SCROLL_PER_ZOOM_LEVEL: f32 = 10.0;

/// Panning speed with the keyboard, in screen points per second
/// (so it feels the same at every zoom level).
const PAN_SPEED: f32 = 900.0;

/// The view may go this far (in screen points) past the bottom of the world,
/// so the floor isn't hidden behind the help text at the bottom of the screen.
const BOTTOM_MARGIN: f32 = 60.0;

/// Explosions shake the picture by up to this much, in screen points.
const MAX_SHAKE: f32 = 14.0;
/// How quickly the shaking fades (higher = faster).
const SHAKE_FADE: f32 = 7.0;

/// How quickly the camera catches up with the player (higher = faster).
const FOLLOW_SPEED: f32 = 8.0;

pub struct Camera {
    /// The point of the world (in cells) shown at the center of the screen.
    center: Vec2,
    /// Index into ZOOM_LEVELS.
    zoom_level: usize,
    /// Scroll-wheel movement that hasn't added up to a zoom step yet.
    unused_scroll: f32,
    world_size: Vec2,
    /// How strongly the picture shakes, in screen points.
    shake: f32,
    /// Where the shaking has moved the picture right now.
    shake_offset: Vec2,
}

impl Camera {
    /// Starts at the bottom-center of the world, where things pile up.
    pub fn new(world_width: usize, world_height: usize) -> Camera {
        let world_size = vec2(world_width as f32, world_height as f32);
        let mut camera = Camera {
            center: vec2(world_size.x / 2.0, world_size.y),
            zoom_level: START_ZOOM,
            unused_scroll: 0.0,
            world_size,
            shake: 0.0,
            shake_offset: Vec2::ZERO,
        };
        camera.keep_in_world();
        camera
    }

    /// An explosion at `pos` (in the world) shakes the picture: more if
    /// it's big and close.
    pub fn shake_from(&mut self, pos: Vec2, radius: f32) {
        let distance = pos.distance(self.center);
        let closeness = (1.0 - distance / 350.0).max(0.0);
        self.shake = (self.shake + radius * 0.45 * closeness).min(MAX_SHAKE);
    }

    /// Moves the shaking on by one frame.
    pub fn update_shake(&mut self, frame_time: f32) {
        self.shake *= (-SHAKE_FADE * frame_time).exp();
        if self.shake < 0.5 {
            self.shake = 0.0;
        }
        let random = || rand::gen_range(-1.0, 1.0);
        self.shake_offset = (vec2(random(), random()) * self.shake).round();
    }

    /// The point of the world (in cells) in the middle of the screen.
    pub fn center(&self) -> Vec2 {
        self.center
    }

    /// Screen points per cell.
    pub fn scale(&self) -> f32 {
        ZOOM_LEVELS[self.zoom_level] / screen_dpi_scale()
    }

    /// Converts a world position (in cells) to a screen position (in points).
    pub fn world_to_screen(&self, world: Vec2) -> Vec2 {
        let screen_center = vec2(screen_width(), screen_height()) / 2.0;
        screen_center + (world - self.center) * self.scale() + self.shake_offset
    }

    /// Converts a screen position to a world position. Round down
    /// (`.floor()`) to get the cell it's in.
    pub fn screen_to_world(&self, screen: Vec2) -> Vec2 {
        let screen_center = vec2(screen_width(), screen_height()) / 2.0;
        self.center + (screen - screen_center) / self.scale()
    }

    /// Pans with WASD / arrow keys and zooms with the scroll wheel.
    pub fn handle_input(&mut self, mouse: Vec2, frame_time: f32) {
        self.pan_with_keys(frame_time);
        self.zoom_with_wheel(mouse);
    }

    /// Moves smoothly toward `target` (a world position), so it ends up in
    /// the middle of the screen.
    pub fn follow(&mut self, target: Vec2, frame_time: f32) {
        // Covers a share of the remaining distance each frame. Using `exp`
        // makes it the same speed at any frame rate.
        let share = 1.0 - (-FOLLOW_SPEED * frame_time).exp();
        self.center += (target - self.center) * share;
        self.keep_in_world();
    }

    /// Jumps straight to `target` (a world position), without moving there
    /// smoothly. Used when a map is loaded.
    pub fn center_on(&mut self, target: Vec2) {
        self.center = target;
        self.keep_in_world();
    }

    fn pan_with_keys(&mut self, frame_time: f32) {
        let mut direction = Vec2::ZERO;
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
            direction.x -= 1.0;
        }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
            direction.x += 1.0;
        }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
            direction.y -= 1.0;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
            direction.y += 1.0;
        }
        self.center += direction * PAN_SPEED * frame_time / self.scale();
        self.keep_in_world();
    }

    /// Zooms with the scroll wheel, toward the mouse pointer.
    pub fn zoom_with_wheel(&mut self, mouse: Vec2) {
        self.unused_scroll += mouse_wheel().1;
        while self.unused_scroll >= SCROLL_PER_ZOOM_LEVEL {
            self.unused_scroll -= SCROLL_PER_ZOOM_LEVEL;
            self.zoom_at(mouse, 1);
        }
        while self.unused_scroll <= -SCROLL_PER_ZOOM_LEVEL {
            self.unused_scroll += SCROLL_PER_ZOOM_LEVEL;
            self.zoom_at(mouse, -1);
        }

        self.keep_in_world();
    }

    /// Zooms in (`change` = 1) or out (-1) one level, keeping the world
    /// point under `screen_point` (the mouse) where it is on screen.
    fn zoom_at(&mut self, screen_point: Vec2, change: i32) {
        let new_level = self.zoom_level as i32 + change;
        if new_level < 0 || new_level >= ZOOM_LEVELS.len() as i32 {
            return;
        }
        let before = self.screen_to_world(screen_point);
        self.zoom_level = new_level as usize;
        let after = self.screen_to_world(screen_point);
        self.center += before - after;
    }

    /// Stops the view from moving past the world's edges (plus the bottom
    /// margin). If the whole world fits on screen along an axis, it's
    /// centered on that axis.
    fn keep_in_world(&mut self) {
        let half_view = vec2(screen_width(), screen_height()) / (2.0 * self.scale());
        let bottom_margin = BOTTOM_MARGIN / self.scale(); // in cells
        self.center.x = clamp_or_center(self.center.x, half_view.x, self.world_size.x);
        self.center.y = clamp_or_center(
            self.center.y,
            half_view.y,
            self.world_size.y + bottom_margin,
        );
    }
}

/// For one axis: keeps `center` between `half_view` and
/// `area_size - half_view`, or returns the middle of the area if the view
/// is bigger than the area.
fn clamp_or_center(center: f32, half_view: f32, area_size: f32) -> f32 {
    if 2.0 * half_view >= area_size {
        area_size / 2.0
    } else {
        center.clamp(half_view, area_size - half_view)
    }
}
