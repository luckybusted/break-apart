use super::*;

const WIDTH: usize = 120;
const HEIGHT: usize = 80;

fn setup() -> (World, Bodies, Particles) {
    let world = World::new(WIDTH, HEIGHT);
    let bodies = Bodies::new(&world);
    (world, bodies, Particles::new())
}

/// Fills the rectangle from (x0, y0) to (x1, y1), both included.
fn fill(world: &mut World, (x0, y0): (i32, i32), (x1, y1): (i32, i32), material: Material) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            world.set(x, y, material);
        }
    }
}

fn run(world: &mut World, bodies: &mut Bodies, particles: &mut Particles, steps: usize) {
    for _ in 0..steps {
        particles.update(world);
        world.update();
        bodies.update(world, particles);
    }
}

fn count(world: &World, material: Material) -> usize {
    let mut n = 0;
    for y in 0..world.height as i32 {
        for x in 0..world.width as i32 {
            if world.get(x, y) == Some(material) {
                n += 1;
            }
        }
    }
    n
}

/// True if (x, y) is stone that is part of the static world.
fn static_stone(world: &World, x: i32, y: i32) -> bool {
    world
        .cell(x, y)
        .is_some_and(|c| c.material == Material::Stone && c.body == 0)
}

/// Turns a filled rectangle into a loose object right away.
fn make_object(
    world: &mut World,
    bodies: &mut Bodies,
    particles: &mut Particles,
    (x0, y0): (i32, i32),
    (x1, y1): (i32, i32),
    material: Material,
) {
    fill(world, (x0, y0), (x1, y1), material);
    let mut cells = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            cells.push((x, y, world.take_cell(x, y)));
        }
    }
    bodies.spawn_piece(cells, Pose::IDENTITY, Motion::STILL, particles);
}

#[test]
fn a_floating_block_stays_when_chipped() {
    let (mut world, mut bodies, mut particles) = setup();
    fill(&mut world, (40, 20), (60, 30), Material::Stone);
    world.set(40, 20, Material::Empty); // knock off a corner
    run(&mut world, &mut bodies, &mut particles, 60);
    assert_eq!(bodies.len(), 0);
    assert!(static_stone(&world, 50, 25));
    assert_eq!(count(&world, Material::Stone), 21 * 11 - 1);
}

#[test]
fn a_piece_cut_off_a_wall_falls_and_the_rest_stays() {
    let (mut world, mut bodies, mut particles) = setup();
    // A beam sticking out of the left edge of the world.
    fill(&mut world, (0, 20), (40, 24), Material::Stone);
    fill(&mut world, (30, 20), (30, 24), Material::Empty); // cut through it
    run(&mut world, &mut bodies, &mut particles, 1);
    assert_eq!(bodies.len(), 1);
    run(&mut world, &mut bodies, &mut particles, 150);

    assert!(static_stone(&world, 10, 22), "the part at the wall stays");
    assert_ne!(
        world.get(35, 22),
        Some(Material::Stone),
        "the cut-off part fell"
    );
    // The cut-off part (10 x 5 cells) landed on the floor, in one piece.
    let mut landed = 0;
    for y in 70..HEIGHT as i32 {
        for x in 0..WIDTH as i32 {
            if world.get(x, y) == Some(Material::Stone) {
                landed += 1;
            }
        }
    }
    assert!(landed >= 45, "only {landed} cells landed");
    assert_eq!(count(&world, Material::Stone), 30 * 5 + 10 * 5);
}

#[test]
fn a_floating_structure_keeps_its_biggest_piece() {
    let (mut world, mut bodies, mut particles) = setup();
    fill(&mut world, (40, 20), (80, 24), Material::Stone);
    fill(&mut world, (50, 20), (50, 24), Material::Empty); // cut near the left end
    run(&mut world, &mut bodies, &mut particles, 150);
    assert!(static_stone(&world, 60, 22), "the big part stays");
    assert_ne!(
        world.get(45, 22),
        Some(Material::Stone),
        "the small part fell"
    );
}

#[test]
fn a_tower_comes_loose_when_its_base_is_shot() {
    let (mut world, mut bodies, mut particles) = setup();
    // A tower standing on the floor (the bottom edge holds it).
    fill(&mut world, (50, 40), (55, 79), Material::Stone);
    fill(&mut world, (50, 70), (55, 70), Material::Empty);
    run(&mut world, &mut bodies, &mut particles, 1);
    assert_eq!(bodies.len(), 1);
    assert!(
        world.cell(52, 50).is_some_and(|c| c.body != 0),
        "the top is loose"
    );
    assert!(static_stone(&world, 52, 75), "the base stays");
}

#[test]
fn tiny_pieces_fly_off_as_chips() {
    let (mut world, mut bodies, mut particles) = setup();
    fill(&mut world, (0, 20), (40, 24), Material::Stone);
    world.set(60, 22, Material::Stone);
    world.set(61, 22, Material::Stone);
    // Hang the 2 cells on the beam with one cell, then remove that cell.
    fill(&mut world, (41, 22), (59, 22), Material::Stone);
    fill(&mut world, (41, 22), (59, 22), Material::Empty);
    run(&mut world, &mut bodies, &mut particles, 1);
    assert_eq!(bodies.len(), 0);
    assert!(particles.len() >= 2);
}

#[test]
fn a_loose_object_breaks_in_two_when_cut() {
    let (mut world, mut bodies, mut particles) = setup();
    make_object(
        &mut world,
        &mut bodies,
        &mut particles,
        (20, 70),
        (60, 73),
        Material::Stone,
    );
    run(&mut world, &mut bodies, &mut particles, 120); // let it land
    assert_eq!(bodies.len(), 1);
    // Erase a column through its middle.
    for y in 0..HEIGHT as i32 {
        if world.cell(40, y).is_some_and(|c| c.body != 0) {
            world.set(40, y, Material::Empty);
        }
    }
    run(&mut world, &mut bodies, &mut particles, 1);
    assert_eq!(bodies.len(), 2);
}

#[test]
fn wood_floats_and_stone_sinks() {
    let (mut world, mut bodies, mut particles) = setup();
    fill(&mut world, (0, 40), (119, 79), Material::Water);
    let water = count(&world, Material::Water);
    make_object(
        &mut world,
        &mut bodies,
        &mut particles,
        (20, 10),
        (35, 17),
        Material::Wood,
    );
    make_object(
        &mut world,
        &mut bodies,
        &mut particles,
        (80, 10),
        (91, 17),
        Material::Stone,
    );
    run(&mut world, &mut bodies, &mut particles, 600);

    let height_of = |material: Material| {
        let body = bodies
            .list
            .iter()
            .find(|b| b.cells.iter().any(|c| c.material == material))
            .unwrap();
        bodies.physics.bodies[body.handle].translation().y
    };
    // The water surface is at about y = 38 now (the objects raised it).
    let wood = height_of(Material::Wood);
    let stone = height_of(Material::Stone);
    assert!((32.0..44.0).contains(&wood), "wood is at y = {wood}");
    assert!(stone > 70.0, "stone is at y = {stone}");
    let water_left = count(&world, Material::Water);
    assert!(
        water_left * 100 >= water * 97,
        "water went from {water} to {water_left}"
    );
}

/// Drops a wood object into a pool of `liquid` (turning it as it falls, by
/// `spin` radians per second) and returns how it moves after `steps` steps:
/// (y of its middle, angle, speed, turning speed).
fn drop_wood_into(liquid: Material, spin: f32, steps: usize) -> (f32, f32, f32, f32) {
    let (mut world, mut bodies, mut particles) = setup();
    fill(&mut world, (0, 40), (119, 79), liquid);
    make_object(
        &mut world,
        &mut bodies,
        &mut particles,
        (40, 10),
        (60, 15),
        Material::Wood,
    );
    let handle = bodies.list[0].handle;
    bodies.physics.bodies[handle].set_angvel(spin, true);
    run(&mut world, &mut bodies, &mut particles, steps);
    assert_eq!(bodies.len(), 1);
    let rigid_body = &bodies.physics.bodies[bodies.list[0].handle];
    (
        rigid_body.translation().y,
        rigid_body.rotation().angle(),
        rigid_body.linvel().length(),
        rigid_body.angvel(),
    )
}

#[test]
fn wood_comes_to_rest_in_oil() {
    // It used to keep spinning: rapier keeps torques until they're cleared,
    // so the buoyancy torques of all earlier steps added up.
    let (y, angle, speed, turning) = drop_wood_into(Material::Oil, 0.0, 600);
    assert!(turning.abs() < 0.1, "still turning at {turning} rad/s");
    assert!(speed < 1.0, "still moving at {speed} cells/s");
    // Lying flat (either side up), floating: the oil's surface is at
    // about y = 39 (the object raised it).
    let tilt = angle.sin().abs();
    assert!(tilt < 0.05, "tilted, at angle {angle}");
    assert!((37.0..43.0).contains(&y), "wood is at y = {y}");
}

#[test]
fn spinning_wood_settles_in_water() {
    let (_, angle, speed, turning) = drop_wood_into(Material::Water, 6.0, 900);
    assert!(turning.abs() < 0.1, "still turning at {turning} rad/s");
    assert!(speed < 1.0, "still moving at {speed} cells/s");
    let tilt = angle.sin().abs();
    assert!(tilt < 0.05, "tilted, at angle {angle}");
}

#[test]
fn standing_on_a_floating_plank_pushes_it_down() {
    use crate::player::{Player, PlayerInput};

    let (mut world, mut bodies, mut particles) = setup();
    fill(&mut world, (0, 40), (119, 79), Material::Water);
    make_object(
        &mut world,
        &mut bodies,
        &mut particles,
        (40, 28),
        (79, 33),
        Material::Wood,
    );
    run(&mut world, &mut bodies, &mut particles, 400);
    // How deep the plank is in the water: its middle's y below the surface
    // (which rises as the plank sinks, so measure from there).
    let depth = |bodies: &Bodies| {
        let body = &bodies.list[0];
        let y = bodies.physics.bodies[body.handle].translation().y;
        y - body.surface.expect("the plank should be in water")
    };
    let alone = depth(&bodies);

    // Put the player on top of it, in the middle.
    let top = bodies.list[0].stamped.iter().map(|s| s.1).min().unwrap();
    let mut player = Player::new(vec2(60.0, top as f32));
    let stand = PlayerInput {
        left: false,
        right: false,
        jump: false,
        fly: false,
        aim: vec2(100.0, 0.0),
    };
    for _ in 0..600 {
        player.update(&mut world, &stand);
        particles.update(&mut world);
        world.update();
        bodies.update(&mut world, &mut particles);
    }
    assert_eq!(bodies.len(), 1);
    let loaded = depth(&bodies);
    // 40 x 6 cells of wood carry 240 x (1 - 0.55) = 108 cells of water's
    // weight more than their own; the player weighs 51, so the plank
    // sinks about 51 / 40 = 1.3 rows deeper (and still floats).
    assert!(
        loaded > alone + 0.8 && loaded < alone + 2.5,
        "the plank was {alone} deep, with the player on it {loaded}"
    );
    let rigid_body = &bodies.physics.bodies[bodies.list[0].handle];
    assert!(
        rigid_body.rotation().angle().sin().abs() < 0.05,
        "tipped over"
    );
    assert!(
        (player.pos.y - (top as f32 + 1.3)).abs() < 1.5,
        "the player should be on the plank, at y = {}",
        player.pos.y
    );
}

#[test]
fn a_cut_off_clump_of_earth_and_grass_falls_as_one_piece() {
    let (mut world, mut bodies, mut particles) = setup();
    // Earth hanging from the ceiling by a thin neck, with grass on top.
    fill(&mut world, (50, 0), (52, 20), Material::Earth);
    fill(&mut world, (40, 21), (62, 21), Material::Grass);
    fill(&mut world, (40, 22), (62, 30), Material::Earth);
    fill(&mut world, (50, 10), (52, 10), Material::Empty); // cut the neck
    run(&mut world, &mut bodies, &mut particles, 200);
    assert_eq!(bodies.len(), 1);
    // It landed on the floor of the world.
    assert!((0..120).any(|x| world.get(x, 79) == Some(Material::Earth)));
}
