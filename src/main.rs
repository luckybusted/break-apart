// `mod` tells Rust that these files are part of the program:
// `mod camera;` means "compile src/camera.rs as the module `camera`"
// (or src/world/mod.rs for a module that is a folder, like `world`).
mod background;
mod bodies;
mod camera;
mod chunk;
mod explosions;
mod figure;
mod icon;
mod maps;
mod material;
mod menu;
mod noise;
mod objects;
mod particles;
mod pattern;
mod player;
mod sandbox;
mod sound;
mod weapons;
mod world;

use macroquad::prelude::*;

use background::{Background, Backgrounds};
use bodies::Bodies;
use camera::Camera;
use chunk::CHUNK_SIZE;
use maps::Map;
use material::Material;
use menu::{Action, Logo, Mode, Screen};
use particles::Particles;
use player::{Player, PlayerInput};
use sandbox::{Sandbox, TOOLBAR_MARGIN, draw_button, draw_play_button, play_button_rect};
use sound::Speaker;
use weapons::{Arsenal, Weapon};
use world::World;

/// World size in cells: 16 x 9 chunks of 64 x 64.
const WORLD_WIDTH: usize = 1024;
const WORLD_HEIGHT: usize = 576;

/// The map behind the start screen, and where the camera looks.
const TITLE_MAP: Map = Map::Fortress;
const TITLE_VIEW: Vec2 = vec2(640.0, 390.0);

/// The simulation runs at this fixed rate, whatever the screen's refresh rate
/// (MacBook screens can run at 120 Hz, which would make sand fall twice as fast).
const STEPS_PER_SECOND: f32 = 60.0;

fn window_conf() -> Conf {
    Conf {
        window_title: "Break Apart".to_owned(),
        window_width: 1280,
        window_height: 720,
        icon: None,     // otherwise it's macroquad's logo; ours comes from icon.rs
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
        let width = 156.0;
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

/// Empties the world: all cells, loose objects, flying particles, and the
/// player.
fn clear_all(
    world: &mut World,
    bodies: &mut Bodies,
    particles: &mut Particles,
    player: &mut Option<Player>,
) {
    world.clear();
    bodies.clear();
    particles.clear();
    *player = None;
}

/// Switches the sandbox between building and playing. The player starts in
/// the middle of the screen (or the closest free spot). The world stays as
/// it is, both ways.
fn toggle_sandbox_game(
    mode: &mut Option<Mode>,
    player: &mut Option<Player>,
    world: &mut World,
    camera: &Camera,
) {
    match mode {
        Some(Mode::Sandbox) => {
            // No free spot at all: keep building.
            if let Some(start) = Player::find_start(world, camera.center()) {
                *player = Some(Player::new(start));
                *mode = Some(Mode::SandboxGame);
            }
        }
        Some(Mode::SandboxGame) => {
            *player = None;
            world.set_player_area(None); // liquids may flow there again
            *mode = Some(Mode::Sandbox);
        }
        _ => {}
    }
}

/// What's drawn behind the world in `mode`.
fn background_of(mode: Option<Mode>) -> Background {
    match mode {
        Some(Mode::Game(map)) => map.background(),
        None => TITLE_MAP.background(),
        Some(Mode::Sandbox | Mode::SandboxGame) => Background::Plain(Material::Empty.color()),
    }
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
    icon::show_in_dock();
    // Seed the random number generator, or every run would be identical.
    rand::srand(miniquad::date::now() as u64);

    // `let mut` = a variable we're allowed to change. Plain `let` is like `const`.
    let mut world = World::new(WORLD_WIDTH, WORLD_HEIGHT);
    let mut camera = Camera::new(WORLD_WIDTH, WORLD_HEIGHT);
    let mut particles = Particles::new();
    let mut bodies = Bodies::new(&world);
    let mut sandbox = Sandbox::new();
    let mut arsenal = Arsenal::new();
    let mut backgrounds = Backgrounds::new(WORLD_WIDTH, WORLD_HEIGHT);
    let logo = Logo::new();
    let mut speaker = Speaker::new();
    // Scenery for the start screen. Choosing anything there clears it.
    TITLE_MAP.build(&mut world);
    // One step, so the map's objects appear (the menu stops the simulation).
    bodies.update(&mut world, &mut particles);
    camera.center_on(TITLE_VIEW);
    // `Option<Player>`: there's no player while building in the sandbox.
    let mut player: Option<Player> = None;

    // Each frame we write the changed cells into `image` (in normal memory)
    // and then upload it to `texture` (on the GPU), which we draw scaled up.
    let mut image = Image::gen_image_color(WORLD_WIDTH as u16, WORLD_HEIGHT as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest); // sharp pixels instead of blurry scaling

    // What's being played: nothing (`None`) until it's chosen in the menu.
    let mut mode: Option<Mode> = None;
    // Which menu is open, if any. It starts with the main menu.
    let mut menu: Option<Screen> = Some(Screen::Main);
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
            // Escape goes one step back: from playing to the pause menu
            // and back, from the map picker to the main menu, and from the
            // main menu to the pause menu (if something is being played).
            menu = match menu {
                None => Some(Screen::Pause),
                Some(Screen::Pause) => None,
                Some(Screen::Maps) => Some(Screen::Main),
                Some(Screen::Main) if mode.is_some() => Some(Screen::Pause),
                Some(Screen::Main) => Some(Screen::Main),
            };
        }
        if is_key_pressed(KeyCode::G) {
            show_chunks = !show_chunks;
        }
        if is_key_pressed(KeyCode::M) {
            speaker.toggle_mute();
        }
        if !is_mouse_button_down(MouseButton::Left) {
            mouse_held_from_menu = false;
        }
        let menu_open = menu.is_some();
        if !menu_open && mode.is_some_and(Mode::is_sandbox) {
            let clicked = is_mouse_button_pressed(MouseButton::Left)
                && !mouse_held_from_menu
                && play_button_rect().contains(mouse);
            if clicked || is_key_pressed(KeyCode::P) {
                toggle_sandbox_game(&mut mode, &mut player, &mut world, &camera);
                // This click (or one still held down) mustn't shoot or paint.
                mouse_held_from_menu = is_mouse_button_down(MouseButton::Left);
            }
        }
        let playing = mode.is_some_and(Mode::has_player) && !menu_open;
        show_mouse(!playing); // the crosshair replaces the pointer

        if !menu_open && !mouse_held_from_menu {
            match mode {
                Some(Mode::Sandbox) => {
                    if is_key_pressed(KeyCode::C) {
                        world.clear();
                        bodies.clear();
                    }
                    camera.handle_input(mouse, frame_time);
                    sandbox.handle_input(&mut world, &camera, mouse);
                }
                Some(Mode::Game(_) | Mode::SandboxGame) => {
                    let keys = [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3, KeyCode::Key4];
                    for (key, weapon) in keys.into_iter().zip(Weapon::ALL) {
                        if is_key_pressed(key) {
                            arsenal.selected = weapon;
                        }
                    }
                    camera.zoom_with_wheel(mouse);
                }
                None => {}
            }
        }

        // ---------- Simulation ----------
        // Run as many fixed-size steps as fit in the time that has passed.
        // The cap stops a long hiccup (e.g. dragging the window) from causing
        // a burst of catch-up steps. Everything stands still while the menu
        // is open.
        let step_time = 1.0 / STEPS_PER_SECOND;
        if !menu_open || mode.is_none() {
            backgrounds.update(frame_time); // the start screen has moving clouds
        }
        if menu_open {
            unsimulated_time = 0.0;
        } else {
            unsimulated_time = (unsimulated_time + frame_time).min(step_time * 4.0);
        }
        let aim = camera.screen_to_world(mouse);
        // On fast screens, some frames come without a simulation step.
        let will_step = unsimulated_time >= step_time;
        while unsimulated_time >= step_time {
            // `if let Some(p) = &mut player` = "if there is a player, call it p".
            if playing && let Some(p) = &mut player {
                p.update(&mut world, &read_player_input(aim));
                let trigger = is_mouse_button_down(MouseButton::Left) && !mouse_held_from_menu;
                let (muzzle, direction) = (p.muzzle(), p.aim_direction());
                let noises = &mut world.noises;
                arsenal.update(trigger, muzzle, direction, &mut particles, noises);
            }
            particles.update(&mut world);
            world.update();
            explosions::update(&mut world, &mut particles);
            bodies.update(&mut world, &mut particles);
            // `mem::take` moves the list out and leaves an empty one.
            let blasts = std::mem::take(&mut world.blasts);
            bodies.push_away(&blasts);
            for blast in blasts {
                camera.shake_from(blast.pos, blast.radius);
                if let Some(p) = &mut player {
                    p.push_away(blast);
                }
            }
            unsimulated_time -= step_time;
        }
        if playing && let Some(p) = &player {
            camera.follow(p.center(), frame_time);
        }
        // Frames without a step have no noises, but that doesn't mean it's
        // silent. An open menu does: the simulation stands still.
        if will_step || menu_open {
            speaker.play(&mut world.noises, camera.center());
        }

        camera.update_shake(if menu_open { 1.0 } else { frame_time });

        // ---------- Drawing ----------
        clear_background(Color::from_rgba(8, 8, 12, 255));

        world.draw_to_image(&mut image);
        texture.update(&image);
        let world_corner = camera.world_to_screen(vec2(0.0, 0.0));
        let world_size = vec2(WORLD_WIDTH as f32, WORLD_HEIGHT as f32) * camera.scale();
        // The background first: it shows through the world's empty cells.
        backgrounds.draw(background_of(mode), &camera);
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
            p.draw(&camera, &world, arsenal.selected);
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
            Some(Mode::Sandbox) => {
                sandbox.draw(&world, &camera, mouse);
                draw_play_button(false);
                "P: play  Left: paint  Right: erase  1-7: material  O: object  WASD: move  Scroll: zoom  G: chunks  C: clear  M: sound  Esc: menu"
            }
            Some(Mode::Game(_) | Mode::SandboxGame) => {
                draw_weapon_bar(arsenal.selected);
                if mode == Some(Mode::SandboxGame) {
                    draw_play_button(true);
                }
                if playing {
                    draw_crosshair(mouse);
                }
                "A/D: run  W/Space: jump  Right mouse: fly  Left mouse: shoot  1-4: weapon  Scroll: zoom  M: sound  Esc: menu"
            }
            None => "",
        };

        // (Not on the start screen: there's nothing to help with yet.)
        if mode.is_some() {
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
            let sound = if speaker.is_muted() { " (off)" } else { "" };
            let help = help.replace("M: sound", &format!("M: sound{sound}"));
            let help = format!("{help}  {} FPS", get_fps());
            draw_text(
                &help,
                TOOLBAR_MARGIN,
                screen_height() - 12.0,
                20.0,
                LIGHTGRAY,
            );
        }

        if let Some(screen) = menu
            && let Some(action) = menu::draw_menu(screen, mode, &logo)
        {
            // A map to load, if the action asks for one (loaded below).
            let mut map_to_load = None;
            menu = match action {
                Action::ChooseMap => Some(Screen::Maps),
                Action::MainMenu => Some(Screen::Main),
                Action::Play(map) => {
                    map_to_load = Some(map);
                    None
                }
                Action::Restart => {
                    match mode {
                        Some(Mode::Game(map)) => map_to_load = Some(map),
                        _ => {
                            clear_all(&mut world, &mut bodies, &mut particles, &mut player);
                            mode = Some(Mode::Sandbox); // nothing to play in: build
                        }
                    }
                    None
                }
                Action::TogglePlay => {
                    toggle_sandbox_game(&mut mode, &mut player, &mut world, &camera);
                    None
                }
                Action::Sandbox => {
                    // Coming back to the sandbox keeps what was built there.
                    if mode == Some(Mode::SandboxGame) {
                        toggle_sandbox_game(&mut mode, &mut player, &mut world, &camera);
                    } else if mode != Some(Mode::Sandbox) {
                        clear_all(&mut world, &mut bodies, &mut particles, &mut player);
                        camera = Camera::new(WORLD_WIDTH, WORLD_HEIGHT);
                        mode = Some(Mode::Sandbox);
                    }
                    None
                }
                Action::Resume => None,
            };
            // Loading a map: a fresh world with the player at its start,
            // and the camera on them.
            if let Some(map) = map_to_load {
                clear_all(&mut world, &mut bodies, &mut particles, &mut player);
                let new_player = Player::new(map.build(&mut world));
                bodies.update(&mut world, &mut particles); // its objects appear
                camera.center_on(new_player.center());
                player = Some(new_player);
                mode = Some(Mode::Game(map));
            }
            // The click that chose this mustn't also paint or shoot.
            mouse_held_from_menu = true;
        }

        next_frame().await;
    }
}
