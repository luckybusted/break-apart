//! What's drawn behind the world: it shows through wherever a cell is
//! empty (empty cells are see-through, see `World::color_at`).
//!
//! A background is a stack of pictures, the farthest first. Far pictures
//! move less than the world when the camera moves, near ones almost as much.
//! That makes the scene look deep, and is called parallax. The pictures are
//! made in code when the game starts, one file per background.

use macroquad::prelude::*;

use crate::camera::Camera;

mod cave;
mod sky;

/// The kinds of background.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Background {
    /// One color, as [red, green, blue].
    Plain([u8; 3]),
    /// Blue sky with drifting clouds.
    Sky,
    /// Dim rock walls with caverns behind them.
    Cave,
}

/// One picture of a background, and how it moves.
struct Layer {
    image: Image,
    /// How far it moves on screen when the camera moves: 1 = as much as the
    /// world, 0 = not at all (infinitely far away).
    speed: f32,
    /// How fast it moves on its own, in cells per second to the right.
    drift: f32,
    /// Whether it repeats sideways.
    repeats: bool,
}

impl Layer {
    /// Where the picture's top-left corner is in the world, when the camera
    /// looks at `view`. With the camera at the middle of the world, the
    /// middle of the picture is there too.
    fn corner(&self, view: Vec2, world_size: Vec2, time: f32) -> Vec2 {
        let size = vec2(self.image.width() as f32, self.image.height() as f32);
        let middle = world_size / 2.0;
        let mut corner = middle - size / 2.0 + (view - middle) * (1.0 - self.speed);
        corner.x += self.drift * time;
        if self.repeats {
            // Move it by whole widths until it starts just left of the world
            // (or right at its edge). The copies beside it do the rest.
            corner.x = corner.x.rem_euclid(size.x) - size.x;
        }
        corner
    }
}

/// How big a picture must be so that it still covers the whole world when
/// the camera is in a corner.
fn covering_size(world_size: Vec2, speed: f32) -> (i32, i32) {
    let size = world_size * (2.0 - speed);
    (size.x.ceil() as i32, size.y.ceil() as i32)
}

/// Makes a picture by asking `color` for each pixel.
fn paint((width, height): (i32, i32), color: impl Fn(i32, i32) -> [u8; 4]) -> Image {
    let mut image = Image::gen_image_color(width as u16, height as u16, BLANK);
    for (i, pixel) in image.get_image_data_mut().iter_mut().enumerate() {
        *pixel = color(i as i32 % width, i as i32 / width);
    }
    image
}

/// Holds the pictures of all backgrounds, ready to draw.
pub struct Backgrounds {
    sky: Vec<(Layer, Texture2D)>,
    cave: Vec<(Layer, Texture2D)>,
    world_size: Vec2,
    /// Seconds passed, for the drifting clouds.
    time: f32,
}

impl Backgrounds {
    pub fn new(world_width: usize, world_height: usize) -> Backgrounds {
        let world_size = vec2(world_width as f32, world_height as f32);
        // Copies each picture to the graphics card.
        let upload = |layers: Vec<Layer>| {
            layers
                .into_iter()
                .map(|layer| {
                    let texture = Texture2D::from_image(&layer.image);
                    texture.set_filter(FilterMode::Nearest);
                    (layer, texture)
                })
                .collect()
        };
        Backgrounds {
            sky: upload(sky::layers(world_size)),
            cave: upload(cave::layers(world_size)),
            world_size,
            time: 0.0,
        }
    }

    /// Lets the clouds drift on. Not called while a menu is open.
    pub fn update(&mut self, frame_time: f32) {
        self.time += frame_time;
    }

    /// Draws `background` over the world's area.
    pub fn draw(&self, background: Background, camera: &Camera) {
        let layers = match background {
            Background::Plain([r, g, b]) => {
                let corner = camera.world_to_screen(Vec2::ZERO);
                let size = self.world_size * camera.scale();
                let color = Color::from_rgba(r, g, b, 255);
                draw_rectangle(corner.x, corner.y, size.x, size.y, color);
                return;
            }
            Background::Sky => &self.sky,
            Background::Cave => &self.cave,
        };
        for (layer, texture) in layers {
            let mut corner = layer.corner(camera.center(), self.world_size, self.time);
            self.draw_picture(texture, corner, camera);
            while layer.repeats && corner.x + texture.width() < self.world_size.x {
                corner.x += texture.width();
                self.draw_picture(texture, corner, camera);
            }
        }
    }

    /// Draws a picture with its top-left corner at `corner` in the world,
    /// but only the part that's inside the world.
    fn draw_picture(&self, texture: &Texture2D, corner: Vec2, camera: &Camera) {
        let picture = Rect::new(corner.x, corner.y, texture.width(), texture.height());
        let world = Rect::new(0.0, 0.0, self.world_size.x, self.world_size.y);
        let Some(part) = picture.intersect(world) else {
            return;
        };
        let screen = camera.world_to_screen(part.point());
        draw_texture_ex(
            texture,
            screen.x,
            screen.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(part.size() * camera.scale()),
                source: Some(Rect::new(
                    part.x - corner.x,
                    part.y - corner.y,
                    part.w,
                    part.h,
                )),
                ..Default::default()
            },
        );
    }
}

/// For tests: the background as a picture of the whole world, row by row,
/// the way `Backgrounds::draw` shows it when the camera looks at `view`.
#[cfg(test)]
pub fn as_pixels(background: Background, world_size: Vec2, view: Vec2, time: f32) -> Vec<[u8; 3]> {
    let (width, height) = (world_size.x as i32, world_size.y as i32);
    let (color, layers) = match background {
        Background::Plain(color) => (color, Vec::new()),
        Background::Sky => ([0; 3], sky::layers(world_size)),
        Background::Cave => ([0; 3], cave::layers(world_size)),
    };
    let mut pixels = vec![color; (width * height) as usize];
    for mut layer in layers {
        let corner = layer.corner(view, world_size, time).round();
        let (w, h) = (layer.image.width() as i32, layer.image.height() as i32);
        let data = layer.image.get_image_data_mut();
        for (i, pixel) in pixels.iter_mut().enumerate() {
            let mut x = i as i32 % width - corner.x as i32;
            let y = i as i32 / width - corner.y as i32;
            if layer.repeats {
                x = x.rem_euclid(w);
            }
            if (0..w).contains(&x) && (0..h).contains(&y) {
                let [r, g, b, a] = data[(y * w + x) as usize];
                if a > 0 {
                    *pixel = [r, g, b];
                }
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wherever the camera is, no gaps: the farthest layer covers the world.
    #[test]
    fn backgrounds_cover_the_whole_world() {
        let world_size = vec2(1024.0, 576.0);
        for layers in [sky::layers(world_size), cave::layers(world_size)] {
            let far = &layers[0];
            let size = vec2(far.image.width() as f32, far.image.height() as f32);
            for view in [Vec2::ZERO, world_size / 2.0, world_size] {
                let corner = far.corner(view, world_size, 100.0);
                let end = corner + size;
                assert!(corner.x <= 0.0 && corner.y <= 0.0, "{view}: {corner}");
                assert!(end.x >= world_size.x && end.y >= world_size.y);
            }
        }
    }
}
