//! The menus: the main menu (game or sandbox), the map picker, and the
//! pause menu that Escape opens.

use macroquad::prelude::*;

use crate::maps::Map;

/// What's being played.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// Paint materials with the mouse, in an empty world.
    Sandbox,
    /// Play as the character, in the world painted in the sandbox.
    SandboxGame,
    /// Play as the character, on a map.
    Game(Map),
}

impl Mode {
    /// Is there a player in this mode (rather than a paint brush)?
    pub fn has_player(self) -> bool {
        self != Mode::Sandbox
    }

    /// Building or playing in the sandbox's world?
    pub fn is_sandbox(self) -> bool {
        matches!(self, Mode::Sandbox | Mode::SandboxGame)
    }
}

/// Which menu is open.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    /// Choose game or sandbox.
    Main,
    /// Choose a map to play.
    Maps,
    /// While playing: resume, restart, or go back to the main menu.
    Pause,
}

/// What was clicked in a menu.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    /// Open the map picker.
    ChooseMap,
    Play(Map),
    Sandbox,
    /// In the sandbox: switch between building and playing.
    TogglePlay,
    /// Back to the main menu.
    MainMenu,
    Resume,
    /// Load the map again (or clear the sandbox).
    Restart,
}

/// One button: what it does, its title and a line describing it.
struct Entry {
    action: Action,
    title: &'static str,
    description: &'static str,
}

const PANEL_WIDTH: f32 = 400.0;
const BUTTON_SIZE: Vec2 = vec2(320.0, 50.0);
const BUTTON_GAP: f32 = 14.0;
/// Space above the first button (for the title), and below the last one
/// (for the hint).
const PANEL_TOP: f32 = 76.0;
const PANEL_BOTTOM: f32 = 44.0;

impl Screen {
    fn title(self) -> &'static str {
        match self {
            Screen::Main => "Break Apart",
            Screen::Maps => "Choose a map",
            Screen::Pause => "Paused",
        }
    }

    /// The line at the bottom of the panel: what Escape does here.
    fn hint(self, playing: bool) -> &'static str {
        match self {
            Screen::Main if playing => "Esc: back",
            Screen::Main => "",
            Screen::Maps => "Esc: back",
            Screen::Pause => "Esc: resume",
        }
    }

    /// The buttons of this screen. `mode` is what's being played (if
    /// anything), for the pause menu.
    fn entries(self, mode: Option<Mode>) -> Vec<Entry> {
        match self {
            Screen::Main => vec![
                Entry {
                    action: Action::ChooseMap,
                    title: "Game",
                    description: "Explore a map: run, fly and shoot",
                },
                Entry {
                    action: Action::Sandbox,
                    title: "Sandbox",
                    description: "Build your own world, then play in it",
                },
            ],
            Screen::Maps => {
                // `map` turns each map into its button; `chain` adds "Back".
                Map::ALL
                    .into_iter()
                    .map(|map| Entry {
                        action: Action::Play(map),
                        title: map.name(),
                        description: map.description(),
                    })
                    .chain([Entry {
                        action: Action::MainMenu,
                        title: "Back",
                        description: "",
                    }])
                    .collect()
            }
            Screen::Pause => {
                let restart = match mode {
                    Some(m) if m.is_sandbox() => Entry {
                        action: Action::Restart,
                        title: "Clear world",
                        description: "Start again with an empty world",
                    },
                    _ => Entry {
                        action: Action::Restart,
                        title: "Restart map",
                        description: "Load the map again",
                    },
                };
                let mut entries = vec![Entry {
                    action: Action::Resume,
                    title: "Resume",
                    description: "",
                }];
                match mode {
                    Some(Mode::Sandbox) => entries.push(Entry {
                        action: Action::TogglePlay,
                        title: "Play here",
                        description: "Run, fly and shoot in your world",
                    }),
                    Some(Mode::SandboxGame) => entries.push(Entry {
                        action: Action::TogglePlay,
                        title: "Back to building",
                        description: "Keep the world as it is now",
                    }),
                    _ => {}
                }
                entries.push(restart);
                entries.push(Entry {
                    action: Action::MainMenu,
                    title: "Main menu",
                    description: "Choose another mode or map",
                });
                entries
            }
        }
    }
}

/// Draws the menu `screen` over the (dimmed) game. Returns what was clicked
/// this frame, if anything. `mode` is what's being played, if anything.
pub fn draw_menu(screen: Screen, mode: Option<Mode>) -> Option<Action> {
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::from_rgba(0, 0, 0, 140),
    );
    let entries = screen.entries(mode);
    let buttons_height = entries.len() as f32 * (BUTTON_SIZE.y + BUTTON_GAP) - BUTTON_GAP;
    let panel_size = vec2(PANEL_WIDTH, PANEL_TOP + buttons_height + PANEL_BOTTOM);
    let corner = (vec2(screen_width(), screen_height()) - panel_size) / 2.0;
    draw_rectangle(
        corner.x,
        corner.y,
        panel_size.x,
        panel_size.y,
        Color::from_rgba(20, 20, 30, 240),
    );
    draw_rectangle_lines(
        corner.x,
        corner.y,
        panel_size.x,
        panel_size.y,
        2.0,
        Color::from_rgba(255, 255, 255, 80),
    );
    let margin = (PANEL_WIDTH - BUTTON_SIZE.x) / 2.0;
    draw_text(
        screen.title(),
        corner.x + margin,
        corner.y + 48.0,
        36.0,
        WHITE,
    );

    let mouse = Vec2::from(mouse_position());
    let mut clicked = None;
    for (i, entry) in entries.iter().enumerate() {
        let top_left = corner + vec2(margin, PANEL_TOP + i as f32 * (BUTTON_SIZE.y + BUTTON_GAP));
        let rect = Rect::new(top_left.x, top_left.y, BUTTON_SIZE.x, BUTTON_SIZE.y);
        let hovered = rect.contains(mouse);
        let background = if hovered {
            Color::from_rgba(70, 70, 95, 255)
        } else {
            Color::from_rgba(40, 40, 55, 255)
        };
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, background);
        if entry.description.is_empty() {
            // No description: center the title vertically.
            draw_text(entry.title, rect.x + 14.0, rect.y + 32.0, 24.0, WHITE);
        } else {
            draw_text(entry.title, rect.x + 14.0, rect.y + 22.0, 24.0, WHITE);
            draw_text(
                entry.description,
                rect.x + 14.0,
                rect.y + 41.0,
                18.0,
                LIGHTGRAY,
            );
        }
        if hovered && is_mouse_button_pressed(MouseButton::Left) {
            clicked = Some(entry.action);
        }
    }
    draw_text(
        screen.hint(mode.is_some()),
        corner.x + margin,
        corner.y + panel_size.y - 16.0,
        18.0,
        GRAY,
    );
    clicked
}
