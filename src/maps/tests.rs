use super::*;
use crate::background;
use crate::bodies::Bodies;
use crate::particles::Particles;
use crate::player;

const WIDTH: usize = 1024;
const HEIGHT: usize = 576;

fn build(map: Map) -> (World, Vec2) {
    let mut world = World::new(WIDTH, HEIGHT);
    let spawn = map.build(&mut world);
    (world, spawn)
}

/// The material of every cell, row by row.
fn materials(world: &World) -> Vec<Option<Material>> {
    let mut list = Vec::with_capacity(WIDTH * HEIGHT);
    for y in 0..HEIGHT as i32 {
        for x in 0..WIDTH as i32 {
            list.push(world.get(x, y));
        }
    }
    list
}

#[test]
fn maps_are_the_same_every_time() {
    for map in Map::ALL {
        let (first, spawn_1) = build(map);
        let (second, spawn_2) = build(map);
        assert!(materials(&first) == materials(&second), "{map:?} changed");
        assert_eq!(spawn_1, spawn_2);
    }
}

#[test]
fn the_player_starts_in_free_space_on_the_ground() {
    for map in Map::ALL {
        let (world, spawn) = build(map);
        let left = (spawn.x - player::WIDTH / 2.0).floor() as i32;
        let right = (spawn.x + player::WIDTH / 2.0).ceil() as i32 - 1;
        let top = (spawn.y - player::HEIGHT).floor() as i32;
        let feet = spawn.y as i32;
        for y in top..feet {
            for x in left..=right {
                assert_eq!(
                    world.get(x, y),
                    Some(Material::Empty),
                    "{map:?}: ({x}, {y}) is in the way"
                );
            }
        }
        let ground = world.get(spawn.x as i32, feet);
        assert!(
            ground.is_some_and(|m| m.is_solid()),
            "{map:?}: no ground under the player, but {ground:?}"
        );
    }
}

/// Nothing should move much when a map has just been loaded: pools are
/// already level, sand lies flat, the fortress stands.
#[test]
fn maps_are_at_rest_when_loaded() {
    for map in Map::ALL {
        let (mut world, _) = build(map);
        let objects = world.new_objects.len();
        let mut bodies = Bodies::new(&world);
        let mut particles = Particles::new();
        bodies.update(&mut world, &mut particles); // the objects appear
        let before = materials(&world);
        for _ in 0..300 {
            particles.update(&mut world);
            world.update();
            bodies.update(&mut world, &mut particles);
        }
        assert_eq!(bodies.len(), objects, "{map:?}: something came loose");
        let after = materials(&world);
        let changed = before.iter().zip(&after).filter(|(a, b)| a != b).count();
        assert!(changed < 100, "{map:?}: {changed} cells changed");
    }
}

/// Everything that holds together is connected to an edge of the world.
/// Otherwise it would hang in the air, even with all below it blown up.
#[test]
fn nothing_hangs_in_the_air() {
    for map in Map::ALL {
        let (world, _) = build(map);
        let hanging = hanging_cells(&world);
        assert!(hanging.is_empty(), "{map:?}: {hanging:?} hang in the air");
    }
}

#[test]
fn the_cave_has_its_pools() {
    let (world, _) = build(Map::Cave);
    let count = |material| {
        materials(&world)
            .iter()
            .filter(|&&m| m == Some(material))
            .count()
    };
    assert!(
        count(Material::Water) > 3000,
        "water: {}",
        count(Material::Water)
    );
    assert!(count(Material::Oil) > 1000, "oil: {}", count(Material::Oil));
    assert!(
        count(Material::Sand) > 1000,
        "sand: {}",
        count(Material::Sand)
    );
    assert!(
        count(Material::Wood) > 500,
        "wood: {}",
        count(Material::Wood)
    );
}

/// Not a real test: saves a picture of each map, to look at while working
/// on them. Run with `cargo test save_map_pictures -- --ignored`; the
/// pictures end up in the `target` folder.
#[test]
#[ignore]
fn save_map_pictures() {
    use macroquad::prelude::{BLACK, Image};
    for map in Map::ALL {
        let (mut world, spawn) = build(map);
        let mut image = Image::gen_image_color(WIDTH as u16, HEIGHT as u16, BLACK);
        // So the objects appear.
        Bodies::new(&world).update(&mut world, &mut Particles::new());
        world.draw_to_image(&mut image);
        let pixels = image.get_image_data_mut();
        // The background as it looks when the player has just started.
        let size = vec2(WIDTH as f32, HEIGHT as f32);
        let behind = background::as_pixels(map.background(), size, spawn, 0.0);
        for (pixel, [r, g, b]) in pixels.iter_mut().zip(behind) {
            if pixel[3] == 0 {
                *pixel = [r, g, b, 255];
            }
        }
        // Mark the spawn point in red.
        for dy in 0..12 {
            for dx in -2..=2 {
                let (x, y) = (spawn.x as i32 + dx, spawn.y as i32 - 1 - dy);
                pixels[y as usize * WIDTH + x as usize] = [255, 0, 0, 255];
            }
        }
        // `export_png` saves the rows bottom-up (the way textures are stored
        // for the graphics card), so flip them first.
        let rows: Vec<[u8; 4]> = pixels.chunks(WIDTH).rev().flatten().copied().collect();
        pixels.copy_from_slice(&rows);
        let path = format!("{}/target/map_{map:?}.png", env!("CARGO_MANIFEST_DIR"));
        image.export_png(&path);
        println!("saved {path}");
    }
}
