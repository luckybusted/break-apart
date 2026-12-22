//! Loose objects ("bodies"): pieces of stone, wood and earth that were cut off from
//! everything and now fall, tumble and bounce as solid objects.
//!
//! How it works:
//! - Structure (stone, wood, earth) is part of the grid and stays where it is as
//!   long as it's held: connected to the floor, the walls or the ceiling of
//!   the world. When a cell of structure is destroyed (shot, erased, burned
//!   away), we check whether that cut a piece off. A piece that isn't held by
//!   anything becomes a loose object. If none of the pieces is held (a
//!   structure floating in the sky), the biggest one stays and the rest fall.
//! - A loose object remembers its cells. The rapier2d physics library moves
//!   it as one rigid body (a position and a rotation). Every step we lift its
//!   cells out of the grid, let rapier move it, and write them back at the
//!   new place, rotated. So sand, water, fire and bullets see it as normal
//!   cells, and it's drawn together with the grid.
//! - If some of its cells were destroyed in the meantime, it's rebuilt from
//!   the cells that are left. If those aren't connected anymore, it falls
//!   apart into several objects.
//! - Rapier needs to know the shape of the static ground, too. It gets it as
//!   rectangles, rebuilt per chunk when the ground there changed, and only
//!   near loose objects.
//!
//! Rapier uses its own vector type (`Vector`, from a newer version of the
//! glam math library than macroquad's `Vec2`), so we convert between the two.

use macroquad::prelude::{Vec2, vec2};
use macroquad::rand::gen_range;
use rapier2d::dynamics::{RigidBodyBuilder, RigidBodyHandle};
use rapier2d::geometry::{ColliderBuilder, ColliderHandle, SharedShape};
use rapier2d::math::{Pose, Vector};
use rapier2d::pipeline::PhysicsWorld;

use crate::chunk::CHUNK_SIZE;
use crate::material::Material;
use crate::particles::{Kind, Particle, Particles};
use crate::sound::Sound;
use crate::world::{Blast, Cell, World};

/// Gravity in cells per second², the same as the player's.
const GRAVITY: f32 = 540.0;

/// The length of one simulation step, in seconds.
const STEP_TIME: f32 = 1.0 / 60.0;

/// Pieces with fewer cells than this don't become objects: they fly off as
/// loose chips instead.
const MIN_BODY_CELLS: usize = 4;

/// A piece with more cells than this always counts as held. Finding out
/// whether a huge structure is held takes long, and it's fine for it to stay.
const MAX_BODY_CELLS: usize = 20_000;

/// How much objects grip each other and the ground (0 = ice).
const FRICTION: f32 = 0.7;

/// How much objects bounce (0 = not at all, 1 = forever).
const BOUNCINESS: f32 = 0.1;

/// How much air and liquids slow objects down. Rapier's damping: roughly
/// the share of speed lost per second.
const AIR_DRAG: f32 = 0.05;
const LIQUID_DRAG: f32 = 8.0;

/// Objects that lose at least this much speed at once (in cells per second)
/// hit something, which makes a noise. The rest is how fast and how heavy
/// (as the square root of the mass) they must be for the loudest noise.
const MIN_HIT_SPEED: f32 = 35.0;
const LOUDEST_HIT_SPEED: f32 = 220.0;
const LOUDEST_HIT_SIZE: f32 = 25.0;

/// How hard explosions push objects: the speed (in cells per second) at
/// most, and a factor for heavier ones, which get less of it.
const MAX_BLAST_SPEED: f32 = 260.0;
const BLAST_PUSH: f32 = 70.0;
/// Explosions push objects this many times further than they destroy.
const BLAST_REACH: f32 = 2.0;

/// The ground shape is kept up to date this far (in cells) around objects.
const GROUND_MARGIN: f32 = 12.0;

/// Displaced water or sand looks for free space this far (in cells) around
/// the spot it was pushed out of.
const DISPLACE_RADIUS: i32 = 2;

/// The 8 neighbors of a cell. "Up" comes first, so a search that takes the
/// last one added goes down first (toward the floor, which holds things).
const NEIGHBORS: [(i32, i32); 8] = [
    (0, -1),
    (-1, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (1, 1),
    (0, 1),
];

/// One loose object.
struct Body {
    /// Its number. Its cells in the grid carry it, so we can recognize them.
    id: u32,
    /// Its rigid body in rapier.
    handle: RigidBodyHandle,
    /// Its cells on a little grid of its own (unrotated), row by row.
    /// `Material::Empty` = no cell there.
    cells: Vec<Cell>,
    width: i32,
    height: i32,
    /// The point on the little grid that rapier's position refers to (the
    /// middle of all its cells).
    center: Vec2,
    /// Where its cells are in the world right now: (x, y, index in `cells`).
    stamped: Vec<(i32, i32, usize)>,
    /// True while its cells are lifted out of the world, to be written back
    /// after the physics step.
    lifted: bool,
    /// Where its cells were before they were lifted: free space that
    /// water it pushes aside can flow into.
    vacated: Vec<(i32, i32)>,
    /// The y of the surface of the liquid it was in before the last step
    /// (see `liquid_around`), or `None` if it wasn't in liquid.
    surface: Option<f32>,
    /// How fast it moved before the last physics step.
    old_velocity: Vec2,
    /// What it sounds like when it hits something.
    hit_sound: Sound,
}

/// The rapier rectangles of the static ground in one chunk.
#[derive(Default)]
struct GroundChunk {
    colliders: Vec<ColliderHandle>,
    /// The chunk's solid version (see `World::solid_version`) these were
    /// built from. `None` = never built.
    version: Option<u32>,
}

/// How a loose object was moving, so that the pieces it breaks into keep
/// moving the same way.
#[derive(Clone, Copy)]
struct Motion {
    linvel: Vec2,
    angvel: f32,
    /// The point it was turning around.
    center: Vec2,
}

impl Motion {
    const STILL: Motion = Motion {
        linvel: Vec2::ZERO,
        angvel: 0.0,
        center: Vec2::ZERO,
    };

    /// The velocity of `point` (a moving, turning object moves different
    /// points at different speeds).
    fn velocity_at(self, point: Vec2) -> Vec2 {
        let r = point - self.center;
        self.linvel + vec2(-r.y, r.x) * self.angvel
    }
}

/// A piece of structure found by `flood_fill`.
struct Piece {
    cells: Vec<(i32, i32)>,
    held: bool,
}

pub struct Bodies {
    physics: PhysicsWorld,
    list: Vec<Body>,
    next_id: u32,
    ground: Vec<GroundChunk>,
    /// For `flood_fill`: `marks[i]` is the number of the last fill that
    /// reached cell i, so each fill can tell which cells it has seen.
    marks: Vec<u32>,
    fills: u32,
    /// For the fills of the current update: whether each one was held.
    fill_held: Vec<bool>,
}

impl Bodies {
    pub fn new(world: &World) -> Bodies {
        let mut physics = PhysicsWorld::new();
        // Our y axis points down, so gravity is positive.
        physics.gravity = Vector::new(0.0, GRAVITY);
        physics.integration_parameters.dt = STEP_TIME;
        // Tells rapier how big things typically are (in cells), so its
        // tolerances fit our scale.
        physics.integration_parameters.length_unit = 10.0;

        // Walls around the world, so objects can't leave it.
        let (w, h) = (world.width as f32, world.height as f32);
        let t = 50.0; // wall thickness
        let walls = [
            (w / 2.0, h + t, w / 2.0 + 2.0 * t, t), // floor
            (w / 2.0, -t, w / 2.0 + 2.0 * t, t),    // ceiling
            (-t, h / 2.0, t, h / 2.0 + 2.0 * t),    // left
            (w + t, h / 2.0, t, h / 2.0 + 2.0 * t), // right
        ];
        for (x, y, half_width, half_height) in walls {
            let wall = ColliderBuilder::cuboid(half_width, half_height)
                .translation(Vector::new(x, y))
                .friction(FRICTION);
            physics.insert_collider(wall, None);
        }

        let (chunks_x, chunks_y) = world.chunk_count();
        Bodies {
            physics,
            list: Vec::new(),
            next_id: 1,
            // One `GroundChunk::default()` per chunk.
            ground: std::iter::repeat_with(GroundChunk::default)
                .take(chunks_x * chunks_y)
                .collect(),
            marks: vec![0; world.width * world.height],
            fills: 0,
            fill_held: Vec::new(),
        }
    }

    /// How many loose objects there are.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Removes all objects (their cells are left to the caller, who clears
    /// the world anyway).
    pub fn clear(&mut self) {
        for body in self.list.drain(..) {
            self.physics.remove_body(body.handle);
        }
    }

    /// One simulation step. Call it after `World::update`.
    pub fn update(&mut self, world: &mut World, particles: &mut Particles) {
        self.add_new_objects(world, particles);
        self.apply_bullet_hits(world);
        let old_count = self.list.len();
        self.check_damage(world, particles);
        self.drop_cut_off_pieces(world, particles);
        // `if let ... &&`: only if there are more than before.
        if self.list.len() > old_count
            && let Some(body) = self.list.last()
        {
            let rigid_body = &self.physics.bodies[body.handle];
            let loudness = rigid_body.mass().sqrt() / LOUDEST_HIT_SIZE;
            let pos = from_rapier(rigid_body.translation());
            world
                .noises
                .add(Sound::Crack, pos, loudness.clamp(0.25, 1.0));
        }
        if self.list.is_empty() {
            return;
        }
        self.update_ground(world);
        self.lift(world);
        self.physics.step();
        self.put_back(world);
    }

    /// Turns the objects that were just placed (`World::place_object`) into
    /// loose objects.
    fn add_new_objects(&mut self, world: &mut World, particles: &mut Particles) {
        for (object, left, top) in std::mem::take(&mut world.new_objects) {
            let cells = object
                .cells()
                .into_iter()
                .map(|(x, y, shade)| {
                    let cell = Cell::with_shade(object.material(), shade);
                    (left + x, top + y, cell)
                })
                .collect();
            self.spawn_piece(cells, Pose::IDENTITY, Motion::STILL, particles);
        }
    }

    /// Explosions push the objects around them away, and make them spin.
    pub fn push_away(&mut self, blasts: &[Blast]) {
        for blast in blasts {
            for body in &self.list {
                let rigid_body = &mut self.physics.bodies[body.handle];
                let offset = from_rapier(rigid_body.translation()) - blast.pos;
                let strength = 1.0 - offset.length() / (blast.radius * BLAST_REACH);
                if strength <= 0.0 {
                    continue;
                }
                // A bigger object catches more of the explosion, but only
                // about with its width, while its weight grows with its area.
                // So the speed goes down with the square root of the mass.
                let mass = rigid_body.mass();
                let speed = (blast.radius * BLAST_PUSH / mass.sqrt()).min(MAX_BLAST_SPEED);
                // Slightly upward, so things on the ground lift off.
                let direction = (offset.normalize_or_zero() + vec2(0.0, -0.4)).normalize_or_zero();
                rigid_body.apply_impulse(to_rapier(direction * speed * strength * mass), true);
                let spin = rigid_body.angvel() + gen_range(-6.0, 6.0) * strength;
                rigid_body.set_angvel(spin, true);
            }
        }
    }

    /// Bullets push the objects they hit.
    fn apply_bullet_hits(&mut self, world: &mut World) {
        // `drain(..)` empties the list while going through it.
        for hit in world.body_hits.drain(..) {
            if let Some(body) = self.list.iter().find(|b| b.id == hit.body) {
                let rigid_body = &mut self.physics.bodies[body.handle];
                rigid_body.apply_impulse_at_point(
                    to_rapier(hit.impulse),
                    to_rapier(hit.point),
                    true,
                );
            }
        }
    }

    /// Finds objects that lost cells since the last step (shot, erased,
    /// burned) and rebuilds them from what's left.
    fn check_damage(&mut self, world: &mut World, particles: &mut Particles) {
        let mut i = 0;
        while i < self.list.len() {
            let body = &mut self.list[i];
            let mut lost = Vec::new();
            for &(x, y, index) in &body.stamped {
                // Stamped cells are always inside the world.
                let cell = world.cell(x, y).unwrap();
                if cell.body == body.id && cell.material.is_structure() {
                    // Still there. Keep any change (wood that caught fire).
                    body.cells[index] = cell;
                } else {
                    lost.push(index);
                }
            }
            if lost.is_empty() {
                i += 1;
                continue;
            }
            for index in lost {
                body.cells[index] = Cell::EMPTY;
            }
            // `swap_remove` takes it out of the list (fast: the last one
            // moves into its place, so don't advance `i`).
            let body = self.list.swap_remove(i);
            self.break_up(body, world, particles);
        }
    }

    /// Replaces `body` by new objects made of its remaining cells: one per
    /// connected piece.
    fn break_up(&mut self, mut body: Body, world: &mut World, particles: &mut Particles) {
        lift_cells(&mut body, world);
        let Some(rigid_body) = self.physics.remove_body(body.handle) else {
            return;
        };
        let pose = *rigid_body.position();
        let motion = Motion {
            linvel: from_rapier(rigid_body.linvel()),
            angvel: rigid_body.angvel(),
            center: from_rapier(pose.translation),
        };
        // The little grid's coordinates, turned into world coordinates.
        let grid_to_world = Pose::from_parts(
            pose.translation - pose.transform_vector(to_rapier(body.center)),
            pose.rotation,
        );
        for piece in connected_pieces(&body.cells, body.width, body.height) {
            let cells = piece
                .into_iter()
                .map(|(x, y)| (x, y, body.cells[(y * body.width + x) as usize]))
                .collect();
            self.spawn_piece(cells, grid_to_world, motion, particles);
        }
    }

    /// Turns cells into a new loose object. `cells` are (x, y, cell) on some
    /// grid that `grid_to_world` places in the world. The cells must already
    /// be out of the world: the object writes them back itself.
    fn spawn_piece(
        &mut self,
        cells: Vec<(i32, i32, Cell)>,
        grid_to_world: Pose,
        motion: Motion,
        particles: &mut Particles,
    ) {
        let cell_center = |x: i32, y: i32| vec2(x as f32 + 0.5, y as f32 + 0.5);
        let to_world = |p: Vec2| from_rapier(grid_to_world.transform_point(to_rapier(p)));

        // Tiny pieces fly off as chips (or flames, for burning wood).
        if cells.len() < MIN_BODY_CELLS {
            for (x, y, cell) in cells {
                let pos = to_world(cell_center(x, y));
                let vel = motion.velocity_at(pos) * STEP_TIME; // particles use cells per step
                let kind = match cell.material {
                    Material::Ember => Kind::Flame,
                    material => Kind::Chip(material),
                };
                particles.spawn(Particle::new(pos, vel, kind));
            }
            return;
        }

        // Its own little grid, just big enough.
        let min_x = cells.iter().map(|c| c.0).min().unwrap();
        let min_y = cells.iter().map(|c| c.1).min().unwrap();
        let width = cells.iter().map(|c| c.0).max().unwrap() - min_x + 1;
        let height = cells.iter().map(|c| c.1).max().unwrap() - min_y + 1;
        let id = self.next_id;
        self.next_id += 1;
        let mut grid = vec![Cell::EMPTY; (width * height) as usize];
        let mut sum = Vec2::ZERO;
        for &(x, y, cell) in &cells {
            let (gx, gy) = (x - min_x, y - min_y);
            let mut cell = cell;
            cell.body = id;
            grid[(gy * width + gx) as usize] = cell;
            sum += cell_center(gx, gy);
        }
        let center = sum / cells.len() as f32;
        // It sounds like what most of it is made of.
        let is_mostly = |materials: &[Material]| {
            let matching = |c: &&(i32, i32, Cell)| materials.contains(&c.2.material);
            cells.iter().filter(matching).count() * 2 > cells.len()
        };
        let hit_sound = if is_mostly(&[Material::Wood, Material::Ember]) {
            Sound::Knock
        } else if is_mostly(&[Material::Metal]) {
            Sound::Clang
        } else {
            Sound::Thud
        };

        let world_center = to_world(center + vec2(min_x as f32, min_y as f32));
        let velocity = motion.velocity_at(world_center);
        let rigid_body = RigidBodyBuilder::dynamic()
            .pose(Pose::from_parts(
                to_rapier(world_center),
                grid_to_world.rotation,
            ))
            .linvel(to_rapier(velocity))
            .angvel(motion.angvel)
            .linear_damping(AIR_DRAG)
            .ccd_enabled(true); // so fast objects don't pass through thin walls
        let handle = self.physics.insert_body(rigid_body);

        // Its shape: rectangles covering its cells, one set per material,
        // because each material has its own weight.
        for material in Material::STRUCTURE {
            let filled = |x: i32, y: i32| grid[(y * width + x) as usize].material == material;
            let shapes: Vec<_> = rectangles(width, height, filled)
                .into_iter()
                .map(|r| {
                    let middle = vec2(r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
                    let shape = SharedShape::cuboid(r.w as f32 / 2.0, r.h as f32 / 2.0);
                    (Pose::from_translation(to_rapier(middle - center)), shape)
                })
                .collect();
            if shapes.is_empty() {
                continue;
            }
            let collider = ColliderBuilder::compound(shapes)
                .density(material.weight())
                .friction(FRICTION)
                .restitution(BOUNCINESS);
            self.physics.insert_collider(collider, Some(handle));
        }

        self.list.push(Body {
            id,
            handle,
            cells: grid,
            width,
            height,
            center,
            stamped: Vec::new(),
            lifted: true, // its cells are out of the world: write them in after the step
            vacated: Vec::new(),
            surface: None,
            old_velocity: velocity,
            hit_sound,
        });
    }

    /// Checks the structure cells destroyed since the last step: did that
    /// cut off a piece? Pieces that aren't held by anything fall.
    fn drop_cut_off_pieces(&mut self, world: &mut World, particles: &mut Particles) {
        // `mem::take` moves the list out of the world and leaves an empty one.
        let removed = std::mem::take(&mut world.removed_structure);
        if removed.is_empty() {
            return;
        }
        let first_fill = self.fills + 1;
        self.fill_held.clear();

        // All pieces around all cuts. `mark - first_fill` is a piece's place
        // in this list.
        let mut pieces: Vec<Piece> = Vec::new();
        // Which pieces belonged together until now: `groups[i]` is the
        // number of piece i's group.
        let mut groups: Vec<usize> = Vec::new();

        // Cells destroyed next to each other (one bullet hole) are one cut.
        for cut in touching_groups(removed) {
            // The group of the pieces around this cut.
            let mut group_of_cut = None;
            for &(x, y) in &cut {
                for (dx, dy) in NEIGHBORS {
                    let (nx, ny) = (x + dx, y + dy);
                    if !world.cell(nx, ny).is_some_and(|c| c.is_static_structure()) {
                        continue;
                    }
                    let mut mark = self.marks[ny as usize * world.width + nx as usize];
                    if mark < first_fill {
                        // Not part of a piece we already found.
                        let piece = self.flood_fill(world, nx, ny, first_fill);
                        pieces.push(piece);
                        groups.push(groups.len()); // for now a group of its own
                        mark = self.fills;
                    }
                    let group = groups[(mark - first_fill) as usize];
                    let joined = *group_of_cut.get_or_insert(group);
                    if group != joined {
                        // Two groups at the same cut were one structure.
                        for g in groups.iter_mut().filter(|g| **g == group) {
                            *g = joined;
                        }
                    }
                }
            }
        }

        // A structure that nothing held even before the cuts (painted in the
        // sky) doesn't fall: its biggest piece stays. It takes the whole
        // group to know. An explosion makes many cuts at once, and a cut
        // high up can lie between pieces that another cut, further down,
        // has just separated from the ground.
        let mut stays = vec![false; pieces.len()];
        for group in 0..pieces.len() {
            let members = || (0..pieces.len()).filter(|&i| groups[i] == group);
            if members().any(|i| pieces[i].held) {
                continue;
            }
            // `max_by_key` finds the piece with the most cells.
            if let Some(biggest) = members().max_by_key(|&i| pieces[i].cells.len()) {
                stays[biggest] = true;
            }
        }
        for (piece, stays) in pieces.into_iter().zip(stays) {
            if piece.held || stays {
                continue;
            }
            let cells = piece
                .cells
                .into_iter()
                .map(|(x, y)| (x, y, world.take_cell(x, y)))
                .collect();
            self.spawn_piece(cells, Pose::IDENTITY, Motion::STILL, particles);
        }
    }

    /// Finds the piece of static structure that (x, y) belongs to, and
    /// whether it's held (touches the world's edge). Stops early once it
    /// knows the piece is held: then its cells don't matter.
    fn flood_fill(&mut self, world: &World, x: i32, y: i32, first_fill: u32) -> Piece {
        self.fills += 1;
        let fill = self.fills;
        let (width, height) = (world.width as i32, world.height as i32);
        let index = |x: i32, y: i32| y as usize * world.width + x as usize;

        let mut cells = Vec::new();
        let mut held = false;
        // A list of cells still to visit (taking the last one each time).
        let mut to_visit = vec![(x, y)];
        self.marks[index(x, y)] = fill;
        // `'search:` names the loop, so `break 'search` can leave it from
        // inside the inner loop.
        'search: while let Some((x, y)) = to_visit.pop() {
            cells.push((x, y));
            let at_edge = x == 0 || y == 0 || x == width - 1 || y == height - 1;
            if at_edge || cells.len() > MAX_BODY_CELLS {
                held = true;
                break;
            }
            for (dx, dy) in NEIGHBORS {
                let (nx, ny) = (x + dx, y + dy);
                if !world.cell(nx, ny).is_some_and(|c| c.is_static_structure()) {
                    continue;
                }
                let mark = self.marks[index(nx, ny)];
                if mark == fill {
                    continue; // seen already
                }
                if mark >= first_fill && self.fill_held[(mark - first_fill) as usize] {
                    held = true; // joined a piece that's known to be held
                    break 'search;
                }
                self.marks[index(nx, ny)] = fill;
                to_visit.push((nx, ny));
            }
        }
        self.fill_held.push(held);
        Piece { cells, held }
    }

    /// Keeps rapier's copy of the ground up to date around every object.
    fn update_ground(&mut self, world: &World) {
        let (chunks_x, chunks_y) = world.chunk_count();
        for body in &self.list {
            let rigid_body = &self.physics.bodies[body.handle];
            let position = from_rapier(rigid_body.translation());
            let speed = rigid_body.linvel().length() * STEP_TIME;
            let size = vec2(body.width as f32, body.height as f32).length() / 2.0;
            let reach = size + GROUND_MARGIN + speed * 4.0;
            let to_chunk = |v: f32, count: usize| {
                (v / CHUNK_SIZE as f32).clamp(0.0, count as f32 - 1.0) as usize
            };
            for chunk_y in
                to_chunk(position.y - reach, chunks_y)..=to_chunk(position.y + reach, chunks_y)
            {
                for chunk_x in
                    to_chunk(position.x - reach, chunks_x)..=to_chunk(position.x + reach, chunks_x)
                {
                    let version = world.solid_version(chunk_x, chunk_y);
                    let chunk = &mut self.ground[chunk_y * chunks_x + chunk_x];
                    if chunk.version != Some(version) {
                        rebuild_ground(&mut self.physics, chunk, world, chunk_x, chunk_y);
                        chunk.version = Some(version);
                    }
                }
            }
        }
    }

    /// Before the physics step: lifts moving objects out of the grid, and
    /// lets liquids carry them.
    fn lift(&mut self, world: &mut World) {
        for body in &mut self.list {
            let rigid_body = &mut self.physics.bodies[body.handle];
            // Forces and torques (turning forces) stay until they're
            // cleared, so clear both: buoyancy is worked out anew each step.
            rigid_body.reset_forces(false);
            rigid_body.reset_torques(false);
            body.old_velocity = from_rapier(rigid_body.linvel());
            if body.lifted {
                continue; // new: not in the grid yet
            }
            if rigid_body.is_sleeping() {
                continue; // resting: its cells can stay where they are
            }
            let pose = *rigid_body.position();
            let liquid = liquid_around(body, world);
            let was_dry = body.surface.is_none();
            body.surface = liquid.map(|(surface, _)| surface);
            let speed = body.old_velocity.length();
            if was_dry && body.surface.is_some() && speed > MIN_HIT_SPEED {
                let pos = from_rapier(rigid_body.translation());
                let loudness = hit_loudness(speed, rigid_body.mass());
                world.noises.add(Sound::Splash, pos, loudness);
            }
            let (lift, point, wet) = buoyancy(body, &pose, liquid);
            if lift > 0.0 {
                let force = Vector::new(0.0, -lift * GRAVITY);
                rigid_body.add_force_at_point(force, to_rapier(point), false);
            }
            rigid_body.set_linear_damping(AIR_DRAG + LIQUID_DRAG * wet);
            rigid_body.set_angular_damping(LIQUID_DRAG * wet);
            body.vacated = body.stamped.iter().map(|&(x, y, _)| (x, y)).collect();
            lift_cells(body, world);
            body.lifted = true;
        }
    }

    /// After the physics step: writes the cells of moved objects back into
    /// the grid, at their new position and rotation.
    fn put_back(&mut self, world: &mut World) {
        for body in &mut self.list {
            if !body.lifted {
                continue;
            }
            body.lifted = false;
            let rigid_body = &self.physics.bodies[body.handle];
            let pose = *rigid_body.position();
            // Did it hit something?
            let change = (from_rapier(rigid_body.linvel()) - body.old_velocity).length();
            if change > MIN_HIT_SPEED {
                let loudness = hit_loudness(change, rigid_body.mass());
                let pos = from_rapier(rigid_body.translation());
                world.noises.add(body.hit_sound, pos, loudness);
            }
            let displaced = stamp(body, &pose, world);
            let (Some(left), Some(right)) = (
                body.stamped.iter().map(|s| s.0).min(),
                body.stamped.iter().map(|s| s.0).max(),
            ) else {
                continue; // nothing of it fit into the grid
            };
            // Liquid and sand that were in the way move to where the object
            // just was (so they flow around it), or else to free space nearby.
            //
            // But liquid only goes where the object was if that spot is under
            // the surface. Otherwise (an object floating, or splashing in) it
            // goes on top of the liquid beside the object, which is where the
            // level rises when something sinks in. Put on top of the object, it
            // would raise the level only later, after flowing off, and the
            // object would keep bobbing.
            let surface = body.surface;
            let under_surface = |&(_, y): &(i32, i32)| surface.is_some_and(|s| y as f32 >= s);
            let mut free: Vec<(i32, i32)> = body
                .vacated
                .drain(..)
                .filter(|&(x, y)| world.get(x, y) == Some(Material::Empty))
                .collect();
            for (x, y, cell) in displaced {
                let spot = if cell.material.is_liquid() {
                    nearest(&mut free, x, y, under_surface)
                        .or_else(|| world.surface_spot(left, right, y))
                        .or_else(|| nearest(&mut free, x, y, |_| true))
                } else {
                    nearest(&mut free, x, y, |_| true)
                };
                if let Some((sx, sy)) = spot.or_else(|| find_empty_near(world, x, y)) {
                    world.put_cell(sx, sy, cell);
                }
            }
        }
    }
}

/// Takes the cells of `body` out of the grid (back into the body).
fn lift_cells(body: &mut Body, world: &mut World) {
    for (x, y, index) in body.stamped.drain(..) {
        let cell = world.cell(x, y).unwrap();
        if cell.body == body.id && cell.material.is_structure() {
            body.cells[index] = world.take_cell(x, y);
        }
    }
}

/// Writes the cells of `body` into the grid at `pose`. Returns the liquid
/// and sand cells it pushed out of the way, with their positions.
///
/// It goes through the grid cells the object covers and looks up which of
/// its cells lands there (rather than moving each of its cells to a grid
/// cell), so a rotated object has no holes.
fn stamp(body: &mut Body, pose: &Pose, world: &mut World) -> Vec<(i32, i32, Cell)> {
    // The area of the world the object covers: around its 4 corners.
    let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(fx, fy)| {
        let corner = vec2(fx * body.width as f32, fy * body.height as f32) - body.center;
        from_rapier(pose.transform_point(to_rapier(corner)))
    });
    let min = corners.iter().fold(Vec2::MAX, |a, &b| a.min(b)).floor();
    let max = corners.iter().fold(Vec2::MIN, |a, &b| a.max(b)).ceil();

    let mut displaced = Vec::new();
    for y in min.y as i32..max.y as i32 {
        for x in min.x as i32..max.x as i32 {
            let world_point = Vector::new(x as f32 + 0.5, y as f32 + 0.5);
            let local = from_rapier(pose.inverse_transform_point(world_point)) + body.center;
            let (lx, ly) = (local.x.floor() as i32, local.y.floor() as i32);
            if lx < 0 || ly < 0 || lx >= body.width || ly >= body.height {
                continue;
            }
            let index = (ly * body.width + lx) as usize;
            let cell = body.cells[index];
            if cell.material == Material::Empty {
                continue;
            }
            let Some(target) = world.cell(x, y) else {
                continue; // outside the world
            };
            let in_the_way = target.material.is_liquid() || target.material == Material::Sand;
            if in_the_way {
                displaced.push((x, y, target));
            } else if target.material != Material::Empty && !target.material.is_gas() {
                continue; // something solid is there: leave this cell out for now
            }
            world.put_cell(x, y, cell);
            body.stamped.push((x, y, index));
        }
    }
    displaced
}

/// How liquid carries the object at `pose` (where its cells are now).
/// `liquid` is the surface and weight of the liquid around it, from
/// `liquid_around`. Returns the total lift (in cells of water), the point
/// to push at, and which share of the object is wet (0 to 1).
///
/// Every cell of the object counts as far as it's below the surface, by its
/// exact (unrounded, rotated) position. So the lift changes smoothly as the
/// object moves, and a tilted object gets turned back the right way.
///
/// (An earlier version counted whole rows of grid cells, wet if there was
/// liquid at either end. The lift then jumped by a whole row at a time, and
/// liquid the object had just pushed aside counted as "under the surface",
/// so objects kept bobbing and rocking.)
fn buoyancy(body: &Body, pose: &Pose, liquid: Option<(f32, f32)>) -> (f32, Vec2, f32) {
    let Some((surface, weight)) = liquid else {
        return (0.0, Vec2::ZERO, 0.0);
    };
    let (mut submerged, mut point_sum, mut cells) = (0.0, Vec2::ZERO, 0);
    for y in 0..body.height {
        for x in 0..body.width {
            if body.cells[(y * body.width + x) as usize].material == Material::Empty {
                continue;
            }
            cells += 1;
            let local = vec2(x as f32 + 0.5, y as f32 + 0.5) - body.center;
            let middle = from_rapier(pose.transform_point(to_rapier(local)));
            // How much of the cell (1 cell high, from middle.y - 0.5 to
            // middle.y + 0.5) is below the surface. y grows downward.
            let share = (middle.y + 0.5 - surface).clamp(0.0, 1.0);
            submerged += share;
            point_sum += middle * share;
        }
    }
    if submerged == 0.0 {
        return (0.0, Vec2::ZERO, 0.0);
    }
    (
        submerged * weight,
        point_sum / submerged,
        submerged / cells as f32,
    )
}

/// The liquid the object is in, if any: the y of its surface and its
/// weight (see `World::liquid_beside`).
fn liquid_around(body: &Body, world: &World) -> Option<(f32, f32)> {
    // The area the object covers in the grid.
    let left = body.stamped.iter().map(|s| s.0).min()?;
    let right = body.stamped.iter().map(|s| s.0).max()?;
    let top = body.stamped.iter().map(|s| s.1).min()?;
    let bottom = body.stamped.iter().map(|s| s.1).max()?;
    // From one row below its lowest row: its cells are placed in the grid
    // rounded, so its real bottom edge can reach up to a cell lower.
    world.liquid_beside(left, right, top, bottom + 1)
}

/// An empty cell close to (x, y), if there is one.
fn find_empty_near(world: &World, x: i32, y: i32) -> Option<(i32, i32)> {
    for radius in 1..=DISPLACE_RADIUS {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if world.get(x + dx, y + dy) == Some(Material::Empty) {
                    return Some((x + dx, y + dy));
                }
            }
        }
    }
    None
}

/// Takes the spot closest to (x, y) out of `spots`, among those that
/// `allowed` accepts.
fn nearest(
    spots: &mut Vec<(i32, i32)>,
    x: i32,
    y: i32,
    allowed: impl Fn(&(i32, i32)) -> bool,
) -> Option<(i32, i32)> {
    let distance = |&(sx, sy): &(i32, i32)| (sx - x).pow(2) + (sy - y).pow(2);
    let i = (0..spots.len())
        .filter(|&i| allowed(&spots[i]))
        .min_by_key(|&i| distance(&spots[i]))?;
    Some(spots.swap_remove(i))
}

/// Rebuilds rapier's rectangles for the static ground in one chunk.
fn rebuild_ground(
    physics: &mut PhysicsWorld,
    chunk: &mut GroundChunk,
    world: &World,
    chunk_x: usize,
    chunk_y: usize,
) {
    for handle in chunk.colliders.drain(..) {
        // This also wakes up objects resting on it, so they notice.
        physics.remove_collider(handle);
    }
    let (x0, y0) = (chunk_x as i32 * CHUNK_SIZE, chunk_y as i32 * CHUNK_SIZE);
    let width = CHUNK_SIZE.min(world.width as i32 - x0);
    let height = CHUNK_SIZE.min(world.height as i32 - y0);
    let solid = |x: i32, y: i32| {
        world
            .cell(x0 + x, y0 + y)
            .is_some_and(|c| c.is_static_solid())
    };
    for r in rectangles(width, height, solid) {
        let middle = vec2(
            (x0 + r.x) as f32 + r.w as f32 / 2.0,
            (y0 + r.y) as f32 + r.h as f32 / 2.0,
        );
        let collider = ColliderBuilder::cuboid(r.w as f32 / 2.0, r.h as f32 / 2.0)
            .translation(to_rapier(middle))
            .friction(FRICTION);
        chunk
            .colliders
            .push(physics.insert_collider(collider, None));
    }
}

/// A rectangle of cells: corner (x, y), width and height.
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// Covers the cells for which `filled(x, y)` is true (in a width x height
/// area) with few rectangles: each row is cut into runs of filled cells,
/// and a run exactly below a rectangle of the row above extends it.
fn rectangles(width: i32, height: i32, filled: impl Fn(i32, i32) -> bool) -> Vec<Rect> {
    let mut finished = Vec::new();
    let mut open: Vec<Rect> = Vec::new(); // rectangles reaching the row above
    for y in 0..height {
        let mut still_open = Vec::new();
        let mut x = 0;
        while x < width {
            if !filled(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < width && filled(x, y) {
                x += 1;
            }
            let w = x - start;
            match open.iter().position(|r| r.x == start && r.w == w) {
                Some(i) => {
                    let mut rect = open.swap_remove(i);
                    rect.h += 1;
                    still_open.push(rect);
                }
                None => still_open.push(Rect {
                    x: start,
                    y,
                    w,
                    h: 1,
                }),
            }
        }
        finished.append(&mut open); // the ones that didn't continue are done
        open = still_open;
    }
    finished.append(&mut open);
    finished
}

/// Splits the cells of a little grid into connected pieces (cells touching,
/// diagonally too). Returns the (x, y) of each piece's cells.
fn connected_pieces(cells: &[Cell], width: i32, height: i32) -> Vec<Vec<(i32, i32)>> {
    let filled = |x: i32, y: i32| {
        x >= 0
            && y >= 0
            && x < width
            && y < height
            && cells[(y * width + x) as usize].material != Material::Empty
    };
    let mut seen = vec![false; cells.len()];
    let mut pieces = Vec::new();
    for start_y in 0..height {
        for start_x in 0..width {
            let start = (start_y * width + start_x) as usize;
            if seen[start] || !filled(start_x, start_y) {
                continue;
            }
            seen[start] = true;
            let mut piece = Vec::new();
            let mut to_visit = vec![(start_x, start_y)];
            while let Some((x, y)) = to_visit.pop() {
                piece.push((x, y));
                for (dx, dy) in NEIGHBORS {
                    let (nx, ny) = (x + dx, y + dy);
                    if filled(nx, ny) && !seen[(ny * width + nx) as usize] {
                        seen[(ny * width + nx) as usize] = true;
                        to_visit.push((nx, ny));
                    }
                }
            }
            pieces.push(piece);
        }
    }
    pieces
}

/// Splits cells into groups of cells touching each other (diagonally too).
fn touching_groups(mut cells: Vec<(i32, i32)>) -> Vec<Vec<(i32, i32)>> {
    cells.sort_unstable();
    cells.dedup();
    let mut groups = Vec::new();
    while let Some(start) = cells.pop() {
        let mut group = vec![start];
        let mut i = 0;
        while i < group.len() {
            let (x, y) = group[i];
            // Move every cell touching (x, y) from `cells` into the group.
            cells.retain(|&(ox, oy)| {
                let touching = (ox - x).abs() <= 1 && (oy - y).abs() <= 1;
                if touching {
                    group.push((ox, oy));
                }
                !touching
            });
            i += 1;
        }
        groups.push(group);
    }
    groups
}

fn to_rapier(v: Vec2) -> Vector {
    Vector::new(v.x, v.y)
}

fn from_rapier(v: Vector) -> Vec2 {
    vec2(v.x, v.y)
}

/// How loud it is (0 to 1) when something of this `mass` hits something and
/// loses `speed`.
fn hit_loudness(speed: f32, mass: f32) -> f32 {
    (speed / LOUDEST_HIT_SPEED).min(1.0) * (mass.sqrt() / LOUDEST_HIT_SIZE).min(1.0)
}

#[cfg(test)]
mod tests;
