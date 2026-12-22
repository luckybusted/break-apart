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
/// Space above the first button on the main menu below the logo: no title.
const PANEL_TOP_NO_TITLE: f32 = 40.0;

/// Space around the logo.
const LOGO_GAP: f32 = 20.0;
/// Room kept free at the bottom, for the help text.
const HELP_HEIGHT: f32 = 32.0;

/// The game's logo, shown above the main menu and the map picker.
pub struct Logo {
    texture: Texture2D,
}

impl Logo {
    pub fn new() -> Logo {
        // `include_bytes!` puts the file into the program when it's built,
        // so the game doesn't have to find it when it runs. This is the logo
        // in its original size, one pixel per pixel.
        let png = include_bytes!("../assets/logo_1x.png");
        let texture = Texture2D::from_file_with_format(png, Some(ImageFormat::Png));
        texture.set_filter(FilterMode::Nearest); // sharp pixels
        Logo { texture }
    }

    /// Draws the logo above the space for the biggest menu that has one.
    /// Returns the y below it, where the menu goes. In a window too small
    /// for both, it draws nothing and returns `None`.
    fn draw(&self) -> Option<f32> {
        let menu_height = panel_height(Map::ALL.len() + 1, PANEL_TOP); // the map picker
        let free = vec2(
            screen_width() - 2.0 * LOGO_GAP,
            screen_height() - HELP_HEIGHT - menu_height - 3.0 * LOGO_GAP,
        );
        // Every pixel of the logo gets the same whole number of real screen
        // pixels, so they're all equally big.
        let fitting = (free / self.texture.size()).min_element();
        let scale = (fitting * screen_dpi_scale()).floor() / screen_dpi_scale();
        if scale <= 0.0 {
            return None;
        }
        let size = self.texture.size() * scale;
        // The logo and the biggest menu together are in the middle.
        let left_over = screen_height() - HELP_HEIGHT - size.y - LOGO_GAP - menu_height;
        let corner = vec2((screen_width() - size.x) / 2.0, left_over / 2.0).floor();
        draw_texture_ex(
            &self.texture,
            corner.x,
            corner.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                ..Default::default()
            },
        );
        Some(corner.y + size.y + LOGO_GAP)
    }
}

/// The height of a menu with this many buttons.
fn panel_height(buttons: usize, top: f32) -> f32 {
    top + buttons as f32 * (BUTTON_SIZE.y + BUTTON_GAP) - BUTTON_GAP + PANEL_BOTTOM
}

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
pub fn draw_menu(screen: Screen, mode: Option<Mode>, logo: &Logo) -> Option<Action> {
    // Behind the start screen is just scenery, so it's dimmed less.
    let dimming = if mode.is_some() { 140 } else { 30 };
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::from_rgba(0, 0, 0, dimming),
    );
    // The pause menu has no logo: there you want to see your game.
    let below_logo = match screen {
        Screen::Main | Screen::Maps => logo.draw(),
        Screen::Pause => None,
    };
    // The logo already says the game's name.
    let show_title = screen != Screen::Main || below_logo.is_none();
    let panel_top = if show_title {
        PANEL_TOP
    } else {
        PANEL_TOP_NO_TITLE
    };
    let entries = screen.entries(mode);
    let panel_size = vec2(PANEL_WIDTH, panel_height(entries.len(), panel_top));
    let mut corner = (vec2(screen_width(), screen_height()) - panel_size) / 2.0;
    if let Some(y) = below_logo {
        corner.y = y;
    }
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
    if show_title {
        draw_text(
            screen.title(),
            corner.x + margin,
            corner.y + 48.0,
            36.0,
            WHITE,
        );
    }

    let mouse = Vec2::from(mouse_position());
    let mut clicked = None;
    for (i, entry) in entries.iter().enumerate() {
        let top_left = corner + vec2(margin, panel_top + i as f32 * (BUTTON_SIZE.y + BUTTON_GAP));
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
