// `mod` tells Rust that these files are part of the program:
// `mod camera;` means "compile src/camera.rs as the module `camera`"
// (or src/world/mod.rs for a module that is a folder, like `world`).
mod bodies;
mod camera;
mod chunk;
mod material;
mod menu;
mod particles;
mod player;
mod sandbox;
mod weapons;
mod world;

use macroquad::prelude::*;

use bodies::Bodies;
use camera::Camera;
use chunk::CHUNK_SIZE;
use menu::Mode;
use particles::Particles;
use player::{Player, PlayerInput};
use sandbox::{Sandbox, TOOLBAR_MARGIN, draw_button};
use weapons::{Arsenal, Weapon};
use world::World;

/// World size in cells: 16 x 9 chunks of 64 x 64.
const WORLD_WIDTH: usize = 1024;
const WORLD_HEIGHT: usize = 576;

/// The simulation runs at this fixed rate, whatever the screen's refresh rate
/// (MacBook screens can run at 120 Hz, which would make sand fall twice as fast).
const STEPS_PER_SECOND: f32 = 60.0;

/// Where a new player appears: this many cells below the top of the view,
/// so they drop in.
const SPAWN_BELOW_VIEW_TOP: f32 = 30.0;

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

/// Game mode: the weapon buttons in the top-left corner.
fn draw_weapon_bar(selected: Weapon) {
    for (i, weapon) in Weapon::ALL.into_iter().enumerate() {
        // Wider than the material buttons, so "Flamethrower" fits.
        let width = 150.0;
        let rect = Rect::new(
            TOOLBAR_MARGIN + i as f32 * (width + 6.0),
            TOOLBAR_MARGIN,
            width,
            30.0,
        );
        let label = format!("{} {}", i + 1, weapon.name());
        draw_button(rect, &label, weapon == selected);
        draw_rectangle(rect.x + 7.0, rect.y + 7.0, 16.0, 16.0, weapon.color());
    }
}

/// Game mode: crosshair at the mouse pointer (the normal pointer is hidden).
fn draw_crosshair(mouse: Vec2) {
    let color = Color::from_rgba(255, 255, 255, 220);
    let (gap, length) = (4.0, 9.0);
    for direction in [
        vec2(1.0, 0.0),
        vec2(-1.0, 0.0),
        vec2(0.0, 1.0),
        vec2(0.0, -1.0),
    ] {
        let from = mouse + direction * gap;
        let to = mouse + direction * (gap + length);
        draw_line(from.x, from.y, to.x, to.y, 2.0, color);
    }
    draw_circle(mouse.x, mouse.y, 1.5, color);
}

/// Reads the keyboard and mouse into what the player wants to do.
fn read_player_input(aim: Vec2) -> PlayerInput {
    PlayerInput {
        left: is_key_down(KeyCode::A) || is_key_down(KeyCode::Left),
        right: is_key_down(KeyCode::D) || is_key_down(KeyCode::Right),
        jump: is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) || is_key_down(KeyCode::Space),
        fly: is_mouse_button_down(MouseButton::Right),
        aim,
    }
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
    let mut particles = Particles::new();
    let mut bodies = Bodies::new(&world);
    let mut sandbox = Sandbox::new();
    let mut arsenal = Arsenal::new();
    // `Option<Player>`: there's no player until game mode is first chosen.
    let mut player: Option<Player> = None;

    // Each frame we write the changed cells into `image` (in normal memory)
    // and then upload it to `texture` (on the GPU), which we draw scaled up.
    let mut image = Image::gen_image_color(WORLD_WIDTH as u16, WORLD_HEIGHT as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest); // sharp pixels instead of blurry scaling

    let mut mode = Mode::Sandbox;
    let mut menu_open = true; // start with the menu, to pick a mode
    let mut unsimulated_time = 0.0;
    let mut show_chunks = false;
    // After a click in the menu, the button is still held down for a moment.
    // Until it's released, the click mustn't also paint or shoot.
    let mut mouse_held_from_menu = false;

    loop {
        let frame_time = get_frame_time();
        let mouse = Vec2::from(mouse_position());

        // ---------- Input ----------
        if is_key_pressed(KeyCode::Escape) {
            menu_open = !menu_open;
        }
        if is_key_pressed(KeyCode::G) {
            show_chunks = !show_chunks;
        }
        if !is_mouse_button_down(MouseButton::Left) {
            mouse_held_from_menu = false;
        }
        let playing = mode == Mode::Game && !menu_open;
        show_mouse(!playing); // the crosshair replaces the pointer

        if !menu_open && !mouse_held_from_menu {
            match mode {
                Mode::Sandbox => {
                    if is_key_pressed(KeyCode::C) {
                        world.clear();
                        bodies.clear();
                    }
                    camera.handle_input(mouse, frame_time);
                    sandbox.handle_input(&mut world, &camera, mouse);
                }
                Mode::Game => {
                    let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3];
                    for (key, weapon) in keys.into_iter().zip(Weapon::ALL) {
                        if is_key_pressed(key) {
                            arsenal.selected = weapon;
                        }
                    }
                    camera.zoom_with_wheel(mouse);
                }
            }
        }

        // ---------- Simulation ----------
        // Run as many fixed-size steps as fit in the time that has passed.
        // The cap stops a long hiccup (e.g. dragging the window) from causing
        // a burst of catch-up steps. Everything stands still while the menu
        // is open.
        let step_time = 1.0 / STEPS_PER_SECOND;
        if menu_open {
            unsimulated_time = 0.0;
        } else {
            unsimulated_time = (unsimulated_time + frame_time).min(step_time * 4.0);
        }
        let aim = camera.screen_to_world(mouse);
        while unsimulated_time >= step_time {
            // `if let Some(p) = &mut player` = "if there is a player, call it p".
            if playing && let Some(p) = &mut player {
                p.update(&world, &read_player_input(aim));
                let trigger = is_mouse_button_down(MouseButton::Left) && !mouse_held_from_menu;
                arsenal.update(trigger, p.muzzle(), p.aim_direction(), &mut particles);
            }
            particles.update(&mut world);
            world.update();
            bodies.update(&mut world, &mut particles);
            unsimulated_time -= step_time;
        }
        if playing && let Some(p) = &player {
            camera.follow(p.center(), frame_time);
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

        if let Some(p) = &player {
            p.draw(&camera, arsenal.selected.color());
        }
        particles.draw(&camera);

        let stats = if show_chunks {
            format!(
                "{}, {} particles, {} objects",
                draw_chunk_debug(&world, &camera),
                particles.len(),
                bodies.len()
            )
        } else {
            String::new()
        };

        let help = match mode {
            Mode::Sandbox => {
                sandbox.draw(&camera, mouse);
                "Left: paint  Right: erase  1-9: material  WASD/arrows: move  Scroll: zoom  G: chunks  C: clear  Esc: menu"
            }
            Mode::Game => {
                draw_weapon_bar(arsenal.selected);
                if playing {
                    draw_crosshair(mouse);
                }
                "A/D: run  W/Space: jump  Right mouse: fly  Left mouse: shoot  1-3: weapon  Scroll: zoom  Esc: menu"
            }
        };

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
        let help = format!("{help}  {} FPS", get_fps());
        draw_text(
            &help,
            TOOLBAR_MARGIN,
            screen_height() - 12.0,
            20.0,
            LIGHTGRAY,
        );

        if menu_open && let Some(chosen) = menu::draw_menu(mode) {
            if chosen == Mode::Game && player.is_none() {
                // Drop the player in from the top of the view.
                // (Kept inside the world, for when the view is bigger than it.)
                let view_top = camera.screen_to_world(vec2(screen_width() / 2.0, 0.0));
                let spawn = vec2(
                    view_top
                        .x
                        .clamp(player::WIDTH, WORLD_WIDTH as f32 - player::WIDTH),
                    (view_top.y + SPAWN_BELOW_VIEW_TOP).max(player::HEIGHT + 1.0),
                );
                player = Some(Player::new(spawn));
            }
            mode = chosen;
            mouse_held_from_menu = true;
            menu_open = false;
        }

        next_frame().await;
    }
}
