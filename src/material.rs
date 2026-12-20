//! The materials a cell can be made of, and their basic properties.

use macroquad::rand::gen_range;

/// Every cell in the world holds exactly one of these.
///
/// `#[derive(...)]` asks the compiler to write some standard code for us:
/// - `Clone, Copy`: a Material can be copied freely like a number (no ownership worries).
/// - `PartialEq, Eq`: lets us compare with `==`.
/// - `Debug`: lets us print it with `{:?}` while debugging.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Material {
    Empty,
    Sand,
    Water,
    /// A liquid lighter than water (floats on it) that burns fast.
    Oil,
    Stone,
    /// A solid that catches fire.
    Wood,
    /// A flame: rises, flickers, and burns out quickly.
    Fire,
    /// Burning wood: stays in place, burns for a long time, sends up flames.
    Ember,
    Smoke,
    /// Rises, then turns back into water drops (or disappears).
    Steam,
}

impl Material {
    /// The entries of the material picker, in order (keys 1 to 9).
    /// Painting with `Empty` is the eraser.
    pub const PICKER: [Material; 9] = [
        Material::Sand,
        Material::Water,
        Material::Oil,
        Material::Stone,
        Material::Wood,
        Material::Fire,
        Material::Smoke,
        Material::Steam,
        Material::Empty,
    ];

    /// The name shown in the picker.
    pub fn name(self) -> &'static str {
        match self {
            Material::Empty => "Eraser",
            Material::Sand => "Sand",
            Material::Water => "Water",
            Material::Oil => "Oil",
            Material::Stone => "Stone",
            Material::Wood => "Wood",
            Material::Fire => "Fire",
            Material::Ember => "Burning wood",
            Material::Smoke => "Smoke",
            Material::Steam => "Steam",
        }
    }

    /// Base color as [red, green, blue]. Each cell darkens this a little
    /// (see `Cell::shade`) so surfaces don't look flat. Fire, embers, smoke
    /// and steam also change color as they burn or fade (see `Cell::color`).
    pub fn color(self) -> [u8; 3] {
        match self {
            Material::Empty => [18, 16, 24],
            Material::Sand => [222, 190, 110],
            Material::Water => [50, 110, 220],
            Material::Oil => [80, 105, 35],
            Material::Stone => [120, 118, 125],
            Material::Wood => [125, 82, 45],
            Material::Fire => [255, 200, 70],
            Material::Ember => [215, 90, 30],
            Material::Smoke => [85, 85, 90],
            Material::Steam => [205, 210, 220],
        }
    }

    /// How much random darkening a freshly painted cell gets (0 = none).
    pub fn shade_range(self) -> u8 {
        match self {
            Material::Empty => 0,
            Material::Sand => 40,
            Material::Water => 15,
            Material::Oil => 15,
            Material::Stone => 30,
            Material::Wood => 25,
            Material::Fire => 60,
            Material::Ember => 40,
            Material::Smoke => 15,
            Material::Steam => 15,
        }
    }

    /// How many steps a fresh cell lasts, for things that burn out or fade
    /// away. 0 = forever. Random, so a fire or a cloud doesn't vanish all at
    /// once.
    pub fn random_life(self) -> u16 {
        match self {
            Material::Fire => gen_range(20, 50),
            Material::Ember => gen_range(150, 300),
            Material::Smoke => gen_range(120, 240),
            Material::Steam => gen_range(150, 300),
            _ => 0,
        }
    }

    /// Heavier materials sink through lighter ones; gases (below 0, lighter
    /// than empty space) rise. Solids have a high value, but they never
    /// move or get pushed aside anyway.
    fn density(self) -> i8 {
        match self {
            Material::Smoke => -3,
            Material::Steam => -2,
            Material::Fire => -1,
            Material::Empty => 0,
            Material::Oil => 1,
            Material::Water => 2,
            Material::Sand => 3,
            Material::Stone | Material::Wood | Material::Ember => 100,
        }
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Oil)
    }

    /// Gases rise. Flames count as a gas: they rise too, and falling
    /// things pass right through them.
    pub fn is_gas(self) -> bool {
        matches!(self, Material::Fire | Material::Smoke | Material::Steam)
    }

    /// Materials that hold together as one structure: stone, wood and
    /// burning wood. A piece of structure that gets cut off from everything
    /// falls as a loose object. (Sand is solid too, but it's loose grains.)
    pub fn is_structure(self) -> bool {
        matches!(self, Material::Stone | Material::Wood | Material::Ember)
    }

    /// The weight of one cell of a loose object, or of the liquid it floats
    /// in. Water is 1: lighter things float on it, heavier ones sink.
    pub fn weight(self) -> f32 {
        match self {
            Material::Stone => 2.5,
            Material::Wood => 0.55,
            Material::Ember => 0.45,
            Material::Water => 1.0,
            Material::Oil => 0.8,
            _ => 0.0,
        }
    }

    /// Solid things: the player stands on them and bullets break them.
    pub fn is_solid(self) -> bool {
        matches!(
            self,
            Material::Sand | Material::Stone | Material::Wood | Material::Ember
        )
    }

    /// How hard a solid is to shoot through: a bullet loses this much of
    /// its power for every cell it breaks. 0 for things that aren't solid.
    pub fn hardness(self) -> f32 {
        match self {
            Material::Sand => 1.0,
            Material::Ember => 2.0,
            Material::Wood => 3.0,
            Material::Stone => 6.0,
            _ => 0.0,
        }
    }

    /// Things that can be pushed aside: empty space, liquids and gases.
    fn is_fluid(self) -> bool {
        self == Material::Empty || self.is_liquid() || self.is_gas()
    }

    /// Can `self` move into a cell that holds `other`? Only fluids can be
    /// pushed aside. Gases only move into heavier fluids (that's how they
    /// rise, even through water); everything else only into lighter ones
    /// (sand sinks through water, water falls through smoke).
    pub fn can_displace(self, other: Material) -> bool {
        if !other.is_fluid() {
            return false;
        }
        if self.is_gas() {
            self.density() < other.density()
        } else {
            self.density() > other.density()
        }
    }

    /// Does `self` sink into `other` (rather than, say, rise into it)?
    pub fn sinks_into(self, other: Material) -> bool {
        self.density() > other.density()
    }

    /// The chance per step that this catches fire from each burning cell
    /// next to it. 0 = doesn't burn.
    pub fn flammability(self) -> f32 {
        match self {
            Material::Wood => 0.03,
            Material::Oil => 0.3,
            _ => 0.0,
        }
    }
}
