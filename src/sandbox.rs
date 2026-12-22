//! Sandbox mode: paint materials and place objects with the mouse.

use macroquad::prelude::*;

use crate::camera::Camera;
use crate::material::Material;
use crate::objects::Object;
use crate::world::World;

/// Brush radius, in cells.
const BRUSH_RADIUS: i32 = 4;

/// Picker buttons in the top-left corner (screen coordinates).
const BUTTON_WIDTH: f32 = 120.0;
const BUTTON_HEIGHT: f32 = 30.0;
const BUTTON_GAP: f32 = 6.0;
pub const TOOLBAR_MARGIN: f32 = 10.0;

/// The keys for the entries of `Material::PICKER`, with their labels.
const PICKER_KEYS: [(KeyCode, &str); Material::PICKER.len()] = [
    (KeyCode::Key1, "1"),
    (KeyCode::Key2, "2"),
    (KeyCode::Key3, "3"),
    (KeyCode::Key4, "4"),
    (KeyCode::Key5, "5"),
    (KeyCode::Key6, "6"),
    (KeyCode::Key7, "7"),
    (KeyCode::E, "E"),
];

/// What the left mouse button does.
// An enum's variants can carry values, like `{ kind: "paint", material }` in
// a TypeScript union.
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Paint(Material),
    Place(Object),
}

pub struct Sandbox {
    selected: Tool,
    /// Where the brush was last frame, to fill the gap when the mouse moves
    /// fast. `None` when not painting.
    last_brush_cell: Option<(i32, i32)>,
}

impl Sandbox {
    pub fn new() -> Sandbox {
        Sandbox {
            selected: Tool::Paint(Material::Sand),
            last_brush_cell: None,
        }
    }

    /// Picks materials and objects (keys, toolbar). Left mouse paints the
    /// selected material or places the selected object, right mouse always
    /// erases.
    pub fn handle_input(&mut self, world: &mut World, camera: &Camera, mouse: Vec2) {
        for (i, (key, _)) in PICKER_KEYS.into_iter().enumerate() {
            if is_key_pressed(key) {
                self.selected = Tool::Paint(Material::PICKER[i]);
            }
        }
        if is_key_pressed(KeyCode::O) {
            self.selected = Tool::Place(self.next_object());
        }

        let hovered_button = button_under(mouse);
        if is_mouse_button_pressed(MouseButton::Left)
            // `if let Some(tool) = x` runs the block only when x holds a value.
            && let Some(tool) = hovered_button
        {
            self.selected = tool;
        }

        let on_toolbar = hovered_button.is_some() || play_button_rect().contains(mouse);
        let brush = if on_toolbar {
            None
        } else if is_mouse_button_down(MouseButton::Right) {
            Some(Material::Empty)
        } else if let Tool::Paint(material) = self.selected
            && is_mouse_button_down(MouseButton::Left)
        {
            Some(material)
        } else {
            None
        };

        // `match` is like a `switch` that must cover every case.
        match brush {
            Some(material) => {
                let world_pos = camera.screen_to_world(mouse).floor();
                let cell = (world_pos.x as i32, world_pos.y as i32);
                let from = self.last_brush_cell.unwrap_or(cell);
                paint_line(world, from, cell, material);
                self.last_brush_cell = Some(cell);
            }
            None => self.last_brush_cell = None,
        }

        // One object per click.
        if let Tool::Place(object) = self.selected
            && !on_toolbar
            && is_mouse_button_pressed(MouseButton::Left)
        {
            let (left, top) = corner_of(object, camera, mouse);
            world.place_object(object, left, top);
        }
    }

    /// The object after the selected one (the `O` key).
    fn next_object(&self) -> Object {
        let current = Object::ALL
            .iter()
            .position(|&o| self.selected == Tool::Place(o));
        let next = current.map_or(0, |i| (i + 1) % Object::ALL.len());
        Object::ALL[next]
    }

    /// Draws the toolbar, and at the mouse the brush outline or the object
    /// that a click would place.
    pub fn draw(&self, world: &World, camera: &Camera, mouse: Vec2) {
        let on_toolbar = button_under(mouse).is_some() || play_button_rect().contains(mouse);
        if on_toolbar {
            // no preview
        } else if let Tool::Place(object) = self.selected {
            let (left, top) = corner_of(object, camera, mouse);
            let corner = camera.world_to_screen(vec2(left as f32, top as f32));
            // Reddish where there's no room.
            let tint = if world.has_room_for(object, left, top) {
                Color::new(1.0, 1.0, 1.0, 0.7)
            } else {
                Color::new(1.0, 0.3, 0.3, 0.5)
            };
            draw_object(object, corner, camera.scale(), tint);
        } else {
            let radius = (BRUSH_RADIUS as f32 + 0.5) * camera.scale();
            draw_circle_lines(
                mouse.x,
                mouse.y,
                radius,
                1.0,
                Color::from_rgba(255, 255, 255, 120),
            );
        }

        for (i, &material) in Material::PICKER.iter().enumerate() {
            let label = format!("{} {}", PICKER_KEYS[i].1, material.name());
            let rect = button_rect(i, 0);
            draw_button(rect, &label, self.selected == Tool::Paint(material));

            // Color swatch
            let [r, g, b] = material.color();
            let swatch = Rect::new(rect.x + 7.0, rect.y + 7.0, 16.0, 16.0);
            draw_rectangle(
                swatch.x,
                swatch.y,
                swatch.w,
                swatch.h,
                Color::from_rgba(r, g, b, 255),
            );
            if material == Material::Empty {
                // The eraser's swatch would be invisible, so draw an X instead.
                let (x1, y1, x2, y2) = (swatch.x, swatch.y, swatch.right(), swatch.bottom());
                draw_line(x1, y1, x2, y2, 2.0, LIGHTGRAY);
                draw_line(x2, y1, x1, y2, 2.0, LIGHTGRAY);
            }
        }

        for (i, &object) in Object::ALL.iter().enumerate() {
            let rect = button_rect(i, 1);
            draw_button(rect, object.name(), self.selected == Tool::Place(object));
            // A small picture of it, in the middle of a 20 x 20 square.
            let (width, height) = object.size();
            let size = vec2(width as f32, height as f32);
            let scale = (20.0 / size.max_element()).min(1.25);
            let corner = vec2(rect.x + 15.0, rect.y + 15.0) - size * scale / 2.0;
            draw_object(object, corner, scale, WHITE);
        }
    }
}

/// The cell where the object's top left corner goes, so that its middle is
/// at the mouse.
fn corner_of(object: Object, camera: &Camera, mouse: Vec2) -> (i32, i32) {
    let (width, height) = object.size();
    let corner = camera.screen_to_world(mouse) - vec2(width as f32, height as f32) / 2.0;
    (corner.x.round() as i32, corner.y.round() as i32)
}

/// Draws an object on the screen, `scale` points per cell. Its colors are
/// multiplied by `tint`.
fn draw_object(object: Object, corner: Vec2, scale: f32, tint: Color) {
    let palette = object.material().palette();
    for (x, y, shade) in object.cells() {
        let [r, g, b] = palette[shade as usize];
        let color = Color::from_rgba(r, g, b, 255);
        let color = Color::new(color.r * tint.r, color.g * tint.g, color.b * tint.b, tint.a);
        let (x, y) = (corner.x + x as f32 * scale, corner.y + y as f32 * scale);
        draw_rectangle(x, y, scale, scale, color);
    }
}

/// Toolbar button `index`, counted from the left. Row 0 has the materials,
/// row 1 the objects.
pub fn button_rect(index: usize, row: usize) -> Rect {
    Rect::new(
        TOOLBAR_MARGIN + index as f32 * (BUTTON_WIDTH + BUTTON_GAP),
        TOOLBAR_MARGIN + row as f32 * (BUTTON_HEIGHT + BUTTON_GAP),
        BUTTON_WIDTH,
        BUTTON_HEIGHT,
    )
}

/// The button that switches between building and playing, right of the
/// materials.
pub fn play_button_rect() -> Rect {
    Rect::new(
        button_rect(Material::PICKER.len(), 0).x,
        TOOLBAR_MARGIN,
        100.0,
        BUTTON_HEIGHT,
    )
}

/// Draws that button: a green triangle to play, a red square to stop
/// playing and build again.
pub fn draw_play_button(playing: bool) {
    let rect = play_button_rect();
    let (x, y) = (rect.x + 7.0, rect.y + 7.0); // the icon's corner
    if playing {
        draw_button(rect, "P Build", false);
        draw_rectangle(
            x + 1.0,
            y + 1.0,
            14.0,
            14.0,
            Color::from_rgba(230, 90, 80, 255),
        );
    } else {
        draw_button(rect, "P Play", false);
        draw_triangle(
            vec2(x + 1.0, y),
            vec2(x + 1.0, y + 16.0),
            vec2(x + 15.0, y + 8.0),
            Color::from_rgba(110, 210, 90, 255),
        );
    }
}

/// A toolbar button: dark box, label (leaving room for a swatch on the
/// left), and a white frame when selected.
pub fn draw_button(rect: Rect, label: &str, selected: bool) {
    draw_rectangle(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        Color::from_rgba(0, 0, 0, 170),
    );
    draw_text(label, rect.x + 30.0, rect.y + 21.0, 20.0, WHITE);
    if selected {
        draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, WHITE);
    }
}

/// What the toolbar button under the mouse selects, if there is one.
fn button_under(mouse: Vec2) -> Option<Tool> {
    let materials = (0..Material::PICKER.len())
        .find(|&i| button_rect(i, 0).contains(mouse))
        .map(|i| Tool::Paint(Material::PICKER[i]));
    let objects = (0..Object::ALL.len())
        .find(|&i| button_rect(i, 1).contains(mouse))
        .map(|i| Tool::Place(Object::ALL[i]));
    materials.or(objects)
}

/// Fills a circle of cells with `material`. Materials only fill empty cells
/// (so painting water over stone keeps the stone); the eraser clears anything.
fn paint_circle(world: &mut World, center_x: i32, center_y: i32, material: Material) {
    for dy in -BRUSH_RADIUS..=BRUSH_RADIUS {
        for dx in -BRUSH_RADIUS..=BRUSH_RADIUS {
            if dx * dx + dy * dy > BRUSH_RADIUS * BRUSH_RADIUS {
                continue; // corner of the square, outside the circle
            }
            let (x, y) = (center_x + dx, center_y + dy);
            if material == Material::Empty || world.get(x, y) == Some(Material::Empty) {
                world.set(x, y, material);
            }
        }
    }
}

/// Paints circles along the line between two cells. When the mouse moves
/// fast, it jumps many cells between frames; this fills in the gap.
fn paint_line(world: &mut World, from: (i32, i32), to: (i32, i32), material: Material) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = dx.abs().max(dy.abs()).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = from.0 + (dx as f32 * t).round() as i32;
        let y = from.1 + (dy as f32 * t).round() as i32;
        paint_circle(world, x, y, material);
    }
}
