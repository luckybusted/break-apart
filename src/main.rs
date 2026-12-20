// `mod` tells Rust that these files are part of the program:
// `mod world;` means "compile src/world.rs as the module `world`".
mod camera;
mod chunk;
mod material;
mod world;

use macroquad::prelude::*;

use camera::Camera;
use chunk::CHUNK_SIZE;
use material::Material;
use world::World;

/// World size in cells: 16 x 9 chunks of 64 x 64.
const WORLD_WIDTH: usize = 1024;
const WORLD_HEIGHT: usize = 576;

/// Brush radius, in cells.
const BRUSH_RADIUS: i32 = 4;

/// The simulation runs at this fixed rate, whatever the screen's refresh rate
/// (MacBook screens can run at 120 Hz, which would make sand fall twice as fast).
const STEPS_PER_SECOND: f32 = 60.0;

/// Picker buttons in the top-left corner (screen coordinates).
const BUTTON_WIDTH: f32 = 84.0;
const BUTTON_HEIGHT: f32 = 30.0;
const BUTTON_GAP: f32 = 6.0;
const TOOLBAR_MARGIN: f32 = 10.0;

fn window_conf() -> Conf {
    Conf {
        window_title: "Break Apart".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true, // render at full Retina resolution, so pixels stay crisp
        // `..Default::default()` = "every other field gets its default value"
        // (similar to `{ ...defaults, title: "..." }` in TypeScript).
        ..Default::default()
    }
}

fn button_rect(index: usize) -> Rect {
    Rect::new(
        TOOLBAR_MARGIN + index as f32 * (BUTTON_WIDTH + BUTTON_GAP),
        TOOLBAR_MARGIN,
        BUTTON_WIDTH,
        BUTTON_HEIGHT,
    )
}

/// The index of the picker button under the mouse, if any.
fn button_under(mouse: Vec2) -> Option<usize> {
    (0..Material::PICKER.len()).find(|&i| button_rect(i).contains(mouse))
}

/// Fills a circle of cells with `material`. Materials only fill empty cells
/// (so painting water over stone keeps the stone); the eraser clears anything.
/// Fire also sets wood and oil inside the circle on fire.
fn paint_circle(world: &mut World, center_x: i32, center_y: i32, material: Material) {
    for dy in -BRUSH_RADIUS..=BRUSH_RADIUS {
        for dx in -BRUSH_RADIUS..=BRUSH_RADIUS {
            if dx * dx + dy * dy > BRUSH_RADIUS * BRUSH_RADIUS {
                continue; // corner of the square, outside the circle
            }
            let (x, y) = (center_x + dx, center_y + dy);
            if material == Material::Empty || world.get(x, y) == Some(Material::Empty) {
                world.set(x, y, material);
            } else if material == Material::Fire {
                world.ignite(x, y);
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

fn draw_toolbar(selected: Material) {
    for (i, &material) in Material::PICKER.iter().enumerate() {
        let rect = button_rect(i);
        draw_rectangle(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            Color::from_rgba(0, 0, 0, 170),
        );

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
            draw_line(
                swatch.x,
                swatch.y,
                swatch.right(),
                swatch.bottom(),
                2.0,
                LIGHTGRAY,
            );
            draw_line(
                swatch.right(),
                swatch.y,
                swatch.x,
                swatch.bottom(),
                2.0,
                LIGHTGRAY,
            );
        }

        let label = format!("{} {}", i + 1, material.name());
        draw_text(&label, rect.x + 30.0, rect.y + 21.0, 20.0, WHITE);

        if material == selected {
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, WHITE);
        }
    }
}

/// Debug view: the chunk grid, plus the rectangles simulated in the last
/// step. Returns a line of statistics to show on screen.
fn draw_chunk_debug(world: &World, camera: &Camera) -> String {
    let grid_color = Color::from_rgba(255, 255, 255, 40);
    let top_left = camera.world_to_screen(vec2(0.0, 0.0));
    let bottom_right = camera.world_to_screen(vec2(WORLD_WIDTH as f32, WORLD_HEIGHT as f32));
    for x in (0..=WORLD_WIDTH).step_by(CHUNK_SIZE as usize) {
        let screen_x = camera.world_to_screen(vec2(x as f32, 0.0)).x;
        draw_line(
            screen_x,
            top_left.y,
            screen_x,
            bottom_right.y,
            1.0,
            grid_color,
        );
    }
    for y in (0..=WORLD_HEIGHT).step_by(CHUNK_SIZE as usize) {
        let screen_y = camera.world_to_screen(vec2(0.0, y as f32)).y;
        draw_line(
            top_left.x,
            screen_y,
            bottom_right.x,
            screen_y,
            1.0,
            grid_color,
        );
    }

    let rects = world.active_rects();
    let mut active_cells = 0;
    for rect in &rects {
        let corner = camera.world_to_screen(vec2(rect.min_x as f32, rect.min_y as f32));
        let size = vec2(rect.width() as f32, rect.height() as f32) * camera.scale();
        draw_rectangle_lines(corner.x, corner.y, size.x, size.y, 2.0, RED);
        active_cells += rect.width() * rect.height();
    }

    let total_chunks =
        WORLD_WIDTH.div_ceil(CHUNK_SIZE as usize) * WORLD_HEIGHT.div_ceil(CHUNK_SIZE as usize);
    format!(
        "Simulating {} of {} cells in {} of {} chunks",
        active_cells,
        WORLD_WIDTH * WORLD_HEIGHT,
        rects.len(),
        total_chunks
    )
}

// `#[macroquad::main(...)]` sets up the window and runs our `main` inside it.
// `async` / `.await` work like in TypeScript: `next_frame().await` pauses
// until it's time to draw the next frame.
#[macroquad::main(window_conf)]
async fn main() {
    // Seed the random number generator, or every run would be identical.
    rand::srand(miniquad::date::now() as u64);

    // `let mut` = a variable we're allowed to change. Plain `let` is like `const`.
    let mut world = World::new(WORLD_WIDTH, WORLD_HEIGHT);
    let mut camera = Camera::new(WORLD_WIDTH, WORLD_HEIGHT);

    // Each frame we write the changed cells into `image` (in normal memory)
    // and then upload it to `texture` (on the GPU), which we draw scaled up.
    let mut image = Image::gen_image_color(WORLD_WIDTH as u16, WORLD_HEIGHT as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest); // sharp pixels instead of blurry scaling

    let mut selected = Material::Sand;
    let mut last_brush_cell: Option<(i32, i32)> = None;
    let mut unsimulated_time = 0.0;
    let mut show_chunks = false;

    loop {
        // ---------- Input ----------
        let keys = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
            KeyCode::Key9,
        ];
        for (i, key) in keys.into_iter().enumerate() {
            if is_key_pressed(key) {
                selected = Material::PICKER[i];
            }
        }
        if is_key_pressed(KeyCode::C) {
            world.clear();
        }
        if is_key_pressed(KeyCode::G) {
            show_chunks = !show_chunks;
        }

        let mouse = Vec2::from(mouse_position());
        camera.handle_input(mouse, get_frame_time());

        let hovered_button = button_under(mouse);
        if is_mouse_button_pressed(MouseButton::Left) {
            // `if let Some(i) = x` runs the block only when x holds a value.
            if let Some(i) = hovered_button {
                selected = Material::PICKER[i];
            }
        }

        // Left mouse paints the selected material, right mouse always erases.
        let brush = if hovered_button.is_some() {
            None
        } else if is_mouse_button_down(MouseButton::Right) {
            Some(Material::Empty)
        } else if is_mouse_button_down(MouseButton::Left) {
            Some(selected)
        } else {
            None
        };

        // `match` is like a `switch` that must cover every case.
        match brush {
            Some(material) => {
                let world_pos = camera.screen_to_world(mouse).floor();
                let cell = (world_pos.x as i32, world_pos.y as i32);
                let from = last_brush_cell.unwrap_or(cell);
                paint_line(&mut world, from, cell, material);
                last_brush_cell = Some(cell);
            }
            None => last_brush_cell = None,
        }

        // ---------- Simulation ----------
        // Run as many fixed-size steps as fit in the time that has passed.
        // The cap stops a long hiccup (e.g. dragging the window) from causing
        // a burst of catch-up steps.
        let step_time = 1.0 / STEPS_PER_SECOND;
        unsimulated_time = (unsimulated_time + get_frame_time()).min(step_time * 4.0);
        while unsimulated_time >= step_time {
            world.update();
            unsimulated_time -= step_time;
        }

        // ---------- Drawing ----------
        clear_background(Color::from_rgba(8, 8, 12, 255));

        world.draw_to_image(&mut image);
        texture.update(&image);
        let world_corner = camera.world_to_screen(vec2(0.0, 0.0));
        let world_size = vec2(WORLD_WIDTH as f32, WORLD_HEIGHT as f32) * camera.scale();
        draw_texture_ex(
            &texture,
            world_corner.x,
            world_corner.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(world_size),
                ..Default::default()
            },
        );
        // Outline the world, so you can see its edges when zoomed out.
        let edge_color = Color::from_rgba(255, 255, 255, 60);
        draw_rectangle_lines(
            world_corner.x,
            world_corner.y,
            world_size.x,
            world_size.y,
            2.0,
            edge_color,
        );

        let stats = if show_chunks {
            draw_chunk_debug(&world, &camera)
        } else {
            String::new()
        };

        if hovered_button.is_none() {
            let radius = (BRUSH_RADIUS as f32 + 0.5) * camera.scale();
            draw_circle_lines(
                mouse.x,
                mouse.y,
                radius,
                1.0,
                Color::from_rgba(255, 255, 255, 120),
            );
        }

        draw_toolbar(selected);

        // Text at the bottom, on a see-through dark bar so it stays readable
        // over sand and water. The bar is taller when the stats line is shown.
        let bar_height = if stats.is_empty() { 32.0 } else { 56.0 };
        draw_rectangle(
            0.0,
            screen_height() - bar_height,
            screen_width(),
            bar_height,
            Color::from_rgba(0, 0, 0, 150),
        );
        draw_text(&stats, TOOLBAR_MARGIN, screen_height() - 36.0, 20.0, WHITE);
        let help = format!(
            "Left: paint  Right: erase  1-9: material  WASD/arrows: move  Scroll: zoom  G: chunks  C: clear  {} FPS",
            get_fps()
        );
        draw_text(
            &help,
            TOOLBAR_MARGIN,
            screen_height() - 12.0,
            20.0,
            LIGHTGRAY,
        );

        next_frame().await;
    }
}
