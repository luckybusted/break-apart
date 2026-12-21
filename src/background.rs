//! What's drawn behind the world: it shows through wherever a cell is
//! empty (empty cells are see-through, see `Cell::color`).

use macroquad::prelude::*;

/// The kinds of background.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Background {
    /// One color, as [red, green, blue].
    Plain([u8; 3]),
    /// A sky: blue at the top of the world, fading to almost white at the
    /// bottom.
    Sky,
}

/// The sky's color at the top and at the bottom of the world.
const SKY_TOP: [u8; 3] = [70, 130, 215];
const SKY_BOTTOM: [u8; 3] = [240, 245, 250];

/// Holds what's needed to draw the backgrounds.
pub struct Backgrounds {
    /// The sky's gradient: an image 1 pixel wide, stretched over the world.
    /// The graphics card blends between its pixels (linear filtering), so
    /// it looks smooth.
    sky: Texture2D,
}

impl Backgrounds {
    pub fn new() -> Backgrounds {
        let steps: u16 = 64;
        let mut image = Image::gen_image_color(1, steps, WHITE);
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32; // 0 at the top, 1 at the bottom
            let mix = |top: u8, bottom: u8| (top as f32 + (bottom as f32 - top as f32) * t) as u8;
            let color = Color::from_rgba(
                mix(SKY_TOP[0], SKY_BOTTOM[0]),
                mix(SKY_TOP[1], SKY_BOTTOM[1]),
                mix(SKY_TOP[2], SKY_BOTTOM[2]),
                255,
            );
            image.set_pixel(0, i as u32, color);
        }
        let sky = Texture2D::from_image(&image);
        sky.set_filter(FilterMode::Linear);
        Backgrounds { sky }
    }

    /// Draws `background` over the world's area: from `corner` (its
    /// top-left corner on screen), `size` big.
    pub fn draw(&self, background: Background, corner: Vec2, size: Vec2) {
        match background {
            Background::Plain([r, g, b]) => {
                draw_rectangle(
                    corner.x,
                    corner.y,
                    size.x,
                    size.y,
                    Color::from_rgba(r, g, b, 255),
                );
            }
            Background::Sky => {
                draw_texture_ex(
                    &self.sky,
                    corner.x,
                    corner.y,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(size),
                        ..Default::default()
                    },
                );
            }
        }
    }
}
