//! The materials a cell can be made of, and their basic properties.

use macroquad::rand::gen_range;

/// How many colors each material has.
pub const SHADES: usize = 6;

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
    /// Solid ground: holds its shape like stone, but is much softer.
    Earth,
    /// Grows on top of earth. Burns off quickly and leaves the earth bare.
    Grass,
    /// Explodes when it burns, is shot, or is hit by another explosion.
    Tnt,
    /// Can't be broken or burned. Barrels are made of it.
    Metal,
    /// A flame: rises, flickers, and burns out quickly.
    Fire,
    /// Burning wood: stays in place, burns for a long time, sends up flames.
    Ember,
    Smoke,
    /// Rises, then turns back into water drops (or disappears).
    Steam,
}

impl Material {
    /// The entries of the material picker, in order (the keys
    /// are in sandbox.rs).
    /// Painting with `Empty` is the eraser. Fire, smoke and steam aren't
    /// here: they come from playing (flamethrower, burning things). TNT and
    /// metal come as whole objects (see objects.rs).
    pub const PICKER: [Material; 8] = [
        Material::Sand,
        Material::Water,
        Material::Oil,
        Material::Stone,
        Material::Wood,
        Material::Earth,
        Material::Grass,
        Material::Empty,
    ];

    /// The materials that hold together as one structure. A piece of
    /// structure that gets cut off from everything falls as a loose object.
    /// (Sand is solid too, but it's loose grains.)
    pub const STRUCTURE: [Material; 7] = [
        Material::Stone,
        Material::Wood,
        Material::Ember,
        Material::Earth,
        Material::Grass,
        Material::Tnt,
        Material::Metal,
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
            Material::Earth => "Earth",
            Material::Grass => "Grass",
            Material::Tnt => "TNT",
            Material::Metal => "Metal",
            Material::Fire => "Fire",
            Material::Ember => "Burning wood",
            Material::Smoke => "Smoke",
            Material::Steam => "Steam",
        }
    }

    /// The material's 6 fixed colors as [red, green, blue], from darkest to
    /// lightest. Every cell uses one of these: which one comes from the
    /// material's pattern (see pattern.rs) and the light (world/look.rs).
    /// The dark colors lean toward blue or red and the light ones toward
    /// yellow, which looks richer than just darkening one color.
    pub fn palette(self) -> [[u8; 3]; SHADES] {
        match self {
            Material::Empty => [[18, 16, 24]; SHADES],
            Material::Sand => [
                [148, 104, 62],
                [184, 138, 78],
                [208, 166, 94],
                [224, 188, 112],
                [240, 210, 138],
                [252, 234, 176],
            ],
            Material::Water => [
                [22, 48, 120],
                [30, 66, 156],
                [40, 88, 190],
                [52, 110, 214],
                [96, 164, 236],
                [190, 230, 250],
            ],
            Material::Oil => [
                [28, 30, 22],
                [42, 46, 26],
                [58, 64, 30],
                [78, 84, 36],
                [112, 114, 48],
                [170, 164, 84],
            ],
            Material::Stone => [
                [38, 36, 52],
                [62, 60, 78],
                [86, 86, 102],
                [110, 112, 126],
                [138, 142, 152],
                [176, 182, 186],
            ],
            Material::Wood => [
                [52, 30, 30],
                [84, 50, 36],
                [112, 70, 42],
                [142, 92, 52],
                [174, 120, 68],
                [212, 162, 98],
            ],
            Material::Earth => [
                [48, 30, 32],
                [74, 46, 38],
                [98, 62, 44],
                [122, 80, 52],
                [150, 104, 66],
                [184, 138, 88],
            ],
            Material::Grass => [
                [22, 56, 44],
                [34, 84, 48],
                [50, 112, 50],
                [78, 142, 54],
                [120, 176, 62],
                [176, 214, 92],
            ],
            Material::Tnt => [
                [60, 24, 30],
                [110, 30, 34],
                [160, 40, 40],
                [204, 58, 48],
                [232, 104, 72],
                [246, 222, 176],
            ],
            Material::Metal => [
                [30, 38, 52],
                [52, 66, 84],
                [78, 98, 116],
                [108, 132, 148],
                [150, 174, 184],
                [206, 222, 224],
            ],
            Material::Fire => [
                [140, 30, 30],
                [196, 52, 30],
                [232, 92, 32],
                [250, 146, 44],
                [255, 200, 76],
                [255, 240, 160],
            ],
            Material::Ember => [
                [88, 28, 30],
                [140, 40, 30],
                [184, 62, 30],
                [216, 92, 34],
                [244, 140, 48],
                [255, 200, 90],
            ],
            Material::Smoke => [
                [48, 46, 56],
                [60, 58, 68],
                [72, 70, 80],
                [86, 84, 94],
                [100, 98, 108],
                [116, 114, 124],
            ],
            Material::Steam => [
                [150, 160, 180],
                [168, 178, 196],
                [186, 196, 212],
                [204, 212, 224],
                [220, 228, 236],
                [238, 244, 248],
            ],
        }
    }

    /// The material's typical color, for things drawn in one color (the
    /// picker's swatches, flying chips and drops).
    pub fn color(self) -> [u8; 3] {
        self.palette()[3]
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
            Material::Stone
            | Material::Wood
            | Material::Ember
            | Material::Earth
            | Material::Grass
            | Material::Tnt
            | Material::Metal => 100,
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

    /// Part of a structure that holds together (see `STRUCTURE`).
    pub fn is_structure(self) -> bool {
        Material::STRUCTURE.contains(&self)
    }

    /// The weight of one cell of a loose object, or of the liquid it floats
    /// in. Water is 1: lighter things float on it, heavier ones sink.
    pub fn weight(self) -> f32 {
        match self {
            Material::Stone => 2.5,
            Material::Wood => 0.55,
            Material::Ember => 0.45,
            Material::Earth => 1.6,
            Material::Grass => 0.8,
            Material::Tnt => 1.3,
            // Metal itself is much heavier, but barrels are empty inside.
            Material::Metal => 0.4,
            Material::Water => 1.0,
            Material::Oil => 0.8,
            _ => 0.0,
        }
    }

    /// Solid things: the player stands on them and bullets break them.
    pub fn is_solid(self) -> bool {
        self == Material::Sand || self.is_structure()
    }

    /// How hard a solid is to shoot through: a bullet loses this much of
    /// its power for every cell it breaks. 0 for things that aren't solid.
    pub fn hardness(self) -> f32 {
        match self {
            Material::Sand | Material::Grass | Material::Tnt => 1.0,
            Material::Ember | Material::Earth => 2.0,
            Material::Wood => 3.0,
            Material::Stone => 6.0,
            _ => 0.0,
        }
    }

    /// Bullets and explosions can break it. (The eraser removes anything.)
    pub fn is_breakable(self) -> bool {
        self != Material::Metal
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
            Material::Grass => 0.15,
            Material::Tnt => 0.3,
            _ => 0.0,
        }
    }
}
