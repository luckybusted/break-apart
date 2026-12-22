//! What cells look like: their color on screen, from their material's
//! pattern, the light, and (for fire and gases) how long they still last.

use super::{Cell, World};
use crate::material::Material;
use crate::pattern::{has_blade, shade_at, shift};

impl World {
    /// The on-screen color of the cell at (x, y) as [red, green, blue,
    /// alpha]. Empty space is fully see-through (alpha 0), so the background
    /// drawn behind the world shows there.
    ///
    /// It depends only on the cell itself and the ones directly above and
    /// below. Changing a cell redraws the chunks of its direct neighbors, so
    /// looking further away would leave old colors at the chunks' borders.
    pub(super) fn color_at(&self, x: i32, y: i32) -> [u8; 4] {
        let cell = self.cells[self.index(x, y)];
        let shade = match cell.material {
            Material::Empty => {
                // Blades of grass stick out into the air above.
                if self.get(x, y + 1) == Some(Material::Grass) && has_blade(x) {
                    return color(Material::Grass, 4, 255);
                }
                return [0, 0, 0, 0];
            }
            Material::Fire => fire_shade(cell),
            // Shown exactly as in the objects' pictures.
            Material::Tnt | Material::Metal => cell.shade,
            // Burning wood glows, but its grain still shows.
            Material::Ember => {
                let glow = ((cell.life / 6) % 3) as i8 - 1; // -1, 0 or 1
                shift(cell.shade, glow + 1)
            }
            // Smoke and steam get more see-through as they run out, in 4
            // steps instead of smoothly.
            Material::Smoke | Material::Steam => {
                let strength = (cell.life / 25 + 1).min(4) as u8;
                return color(cell.material, cell.shade, strength * 63);
            }
            // A bright line along the surface.
            Material::Water | Material::Oil if self.is_open(x, y - 1) => 5,
            Material::Water | Material::Oil => shade_at(cell.material, x, y),
            // Grains of sand are so small that a full edge would flicker
            // while they fall.
            Material::Sand if self.is_open(x, y - 1) => shift(cell.shade, 1),
            Material::Sand => cell.shade,
            // Solid things are lit from above: a light edge where there's
            // air above, a dark one where there's air below.
            Material::Stone | Material::Wood | Material::Earth | Material::Grass => {
                if self.is_open(x, y - 1) {
                    shift(cell.shade, 2)
                } else if self.is_open(x, y + 1) {
                    shift(cell.shade, -2)
                } else {
                    cell.shade
                }
            }
        };
        color(cell.material, shade, 255)
    }
}

/// Young flames are almost white, dying ones dark red. Every few steps they
/// jump one color down and back, which makes them flicker.
fn fire_shade(cell: Cell) -> u8 {
    let heat = (cell.life / 7).min(5) as u8;
    let flicker = (cell.life / 3 + cell.shade as u16).is_multiple_of(3);
    shift(heat, if flicker { -1 } else { 0 })
}

fn color(material: Material, shade: u8, alpha: u8) -> [u8; 4] {
    let [r, g, b] = material.palette()[shade as usize];
    [r, g, b, alpha]
}
