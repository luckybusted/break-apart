//! The materials a cell can be made of, and their basic properties.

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
    Stone,
}

impl Material {
    /// The entries of the material picker, in order (key 1, 2, 3, 4).
    /// Painting with `Empty` is the eraser.
    pub const PICKER: [Material; 4] = [
        Material::Sand,
        Material::Water,
        Material::Stone,
        Material::Empty,
    ];

    /// The name shown in the picker.
    pub fn name(self) -> &'static str {
        match self {
            Material::Empty => "Eraser",
            Material::Sand => "Sand",
            Material::Water => "Water",
            Material::Stone => "Stone",
        }
    }

    /// Base color as [red, green, blue]. Each cell darkens this a little
    /// (see `Cell::shade`) so surfaces don't look flat.
    pub fn color(self) -> [u8; 3] {
        match self {
            Material::Empty => [18, 16, 24],
            Material::Sand => [222, 190, 110],
            Material::Water => [50, 110, 220],
            Material::Stone => [120, 118, 125],
        }
    }

    /// How much random darkening a freshly painted cell gets (0 = none).
    pub fn shade_range(self) -> u8 {
        match self {
            Material::Empty => 0,
            Material::Sand => 40,
            Material::Water => 15,
            Material::Stone => 30,
        }
    }

    /// Heavier materials sink through lighter liquids.
    fn density(self) -> u8 {
        match self {
            Material::Empty => 0,
            Material::Water => 1,
            Material::Sand => 2,
            Material::Stone => 255,
        }
    }

    /// Can `self` move into a cell that currently holds `other`?
    /// Only empty space and liquids can be pushed aside, and only by
    /// something heavier: water falls into air, sand sinks through water,
    /// but nothing moves into sand or stone.
    pub fn can_displace(self, other: Material) -> bool {
        let other_is_passable = matches!(other, Material::Empty | Material::Water);
        other_is_passable && self.density() > other.density()
    }
}
