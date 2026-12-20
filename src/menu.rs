//! The menu that opens with Escape: choose between sandbox and game mode.

use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// Paint materials with the mouse.
    Sandbox,
    /// Play as the character.
    Game,
}

const PANEL_SIZE: Vec2 = vec2(360.0, 250.0);
const BUTTON_SIZE: Vec2 = vec2(280.0, 50.0);

/// The menu's buttons: the mode each one picks and its description.
const ENTRIES: [(Mode, &str, &str); 2] = [
    (Mode::Sandbox, "Sandbox", "Paint and destroy materials"),
    (Mode::Game, "Game", "Run, fly and shoot"),
];

/// Draws the menu over the (dimmed) game. Returns the mode that was clicked
/// this frame, if any. `current` is highlighted.
pub fn draw_menu(current: Mode) -> Option<Mode> {
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::from_rgba(0, 0, 0, 140),
    );
    let corner = (vec2(screen_width(), screen_height()) - PANEL_SIZE) / 2.0;
    draw_rectangle(
        corner.x,
        corner.y,
        PANEL_SIZE.x,
        PANEL_SIZE.y,
        Color::from_rgba(20, 20, 30, 240),
    );
    draw_rectangle_lines(
        corner.x,
        corner.y,
        PANEL_SIZE.x,
        PANEL_SIZE.y,
        2.0,
        Color::from_rgba(255, 255, 255, 80),
    );
    draw_text("Break Apart", corner.x + 40.0, corner.y + 48.0, 36.0, WHITE);

    let mouse = Vec2::from(mouse_position());
    let mut clicked = None;
    for (i, (mode, title, description)) in ENTRIES.into_iter().enumerate() {
        let top_left = corner + vec2(40.0, 76.0 + i as f32 * (BUTTON_SIZE.y + 14.0));
        let rect = Rect::new(top_left.x, top_left.y, BUTTON_SIZE.x, BUTTON_SIZE.y);
        let hovered = rect.contains(mouse);
        let background = if hovered {
            Color::from_rgba(70, 70, 95, 255)
        } else {
            Color::from_rgba(40, 40, 55, 255)
        };
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, background);
        if mode == current {
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, WHITE);
        }
        draw_text(title, rect.x + 14.0, rect.y + 22.0, 24.0, WHITE);
        draw_text(description, rect.x + 14.0, rect.y + 41.0, 18.0, LIGHTGRAY);
        if hovered && is_mouse_button_pressed(MouseButton::Left) {
            clicked = Some(mode);
        }
    }
    draw_text(
        "Esc: close menu",
        corner.x + 40.0,
        corner.y + PANEL_SIZE.y - 16.0,
        18.0,
        GRAY,
    );
    clicked
}
