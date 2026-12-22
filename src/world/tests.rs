//! Tests for the simulation.

use super::*;

fn run(world: &mut World, steps: usize) {
    for _ in 0..steps {
        world.update();
    }
}

fn count(world: &World, material: Material) -> usize {
    world
        .cells
        .iter()
        .filter(|c| c.material == material)
        .count()
}

/// Runs steps until `done` returns true, for things that happen at a
/// random moment (like a grain sinking). Fails after `max_steps`.
fn run_until(world: &mut World, max_steps: usize, done: impl Fn(&World) -> bool) {
    for _ in 0..max_steps {
        world.update();
        if done(world) {
            return;
        }
    }
    panic!("didn't happen within {max_steps} steps");
}

/// The y coordinates of all cells of `material`.
fn rows_of(world: &World, material: Material) -> Vec<i32> {
    let mut rows = Vec::new();
    for y in 0..world.height as i32 {
        for x in 0..world.width as i32 {
            if world.get(x, y) == Some(material) {
                rows.push(y);
            }
        }
    }
    rows
}

/// True if the grain at (x, y) can't move anymore: the cell below and
/// both diagonals below are full (or outside the world).
fn is_stable(world: &World, x: i32, y: i32) -> bool {
    [(x, y + 1), (x - 1, y + 1), (x + 1, y + 1)]
        .iter()
        .all(|&(bx, by)| world.get(bx, by) != Some(Material::Empty))
}

#[test]
fn sand_falls_to_the_floor() {
    let mut world = World::new(5, 10);
    world.set(2, 0, Material::Sand);
    run(&mut world, 30);
    assert_eq!(rows_of(&world, Material::Sand), vec![9]);
}

#[test]
fn sand_rests_on_stone() {
    let mut world = World::new(5, 10);
    for x in 0..5 {
        world.set(x, 5, Material::Stone);
    }
    world.set(2, 0, Material::Sand);
    run(&mut world, 30);
    assert_eq!(rows_of(&world, Material::Sand), vec![4]);
    assert_eq!(count(&world, Material::Stone), 5);
}

#[test]
fn falling_sand_accelerates() {
    let mut world = World::new(3, 600);
    world.set(1, 0, Material::Sand);
    run(&mut world, 10);
    let early = rows_of(&world, Material::Sand)[0];
    run(&mut world, 10);
    let later = rows_of(&world, Material::Sand)[0] - early;
    assert!(later > early, "fell {early} cells, then {later}");
}

#[test]
fn falling_block_breaks_apart() {
    // A painted 10x10 block of sand shouldn't fall as one solid shape.
    let mut world = World::new(64, 300);
    for y in 0..10 {
        for x in 27..37 {
            world.set(x, y, Material::Sand);
        }
    }
    run(&mut world, 30); // still in the air
    let rows = rows_of(&world, Material::Sand);
    let height = rows.iter().max().unwrap() - rows.iter().min().unwrap() + 1;
    assert!(height > 10, "block is still {height} rows tall");
}

#[test]
fn sand_settles_into_a_stable_pile() {
    let mut world = World::new(9, 6);
    for y in 0..4 {
        world.set(4, y, Material::Sand);
    }
    run(&mut world, 100);
    assert_eq!(count(&world, Material::Sand), 4);
    for y in 0..6 {
        for x in 0..9 {
            if world.get(x, y) == Some(Material::Sand) {
                assert!(
                    is_stable(&world, x, y),
                    "grain at ({x}, {y}) can still move"
                );
            }
        }
    }
}

#[test]
fn sand_sinks_through_water() {
    let mut world = World::new(1, 4);
    world.set(0, 0, Material::Sand);
    world.set(0, 2, Material::Water);
    world.set(0, 3, Material::Water);
    run_until(&mut world, 1000, |w| w.get(0, 3) == Some(Material::Sand));
    assert_eq!(count(&world, Material::Water), 2);
}

#[test]
fn sand_sinks_one_grain_at_a_time() {
    // A full row of sand on deep water: the grains should sink at
    // different speeds, not as one row.
    let mut world = World::new(32, 40);
    for x in 0..32 {
        world.set(x, 9, Material::Sand);
        for y in 10..40 {
            world.set(x, y, Material::Water);
        }
    }
    run(&mut world, 15);
    let mut rows = rows_of(&world, Material::Sand);
    rows.dedup(); // `rows` is sorted, so this leaves each row once
    assert!(rows.len() > 3, "sand is in only {} rows", rows.len());
}

#[test]
fn displaced_water_rises_only_one_cell_per_step() {
    // A 1-wide shaft: 5 grains of sand resting on one drop of water,
    // which rests on stone. No room to splash sideways.
    let mut world = World::new(1, 7);
    for y in 0..5 {
        world.set(0, y, Material::Sand);
    }
    world.set(0, 5, Material::Water);
    world.set(0, 6, Material::Stone);
    // Wait for the step in which the bottom grain sinks...
    run_until(&mut world, 1000, |w| w.get(0, 5) == Some(Material::Sand));
    // ...then the water has moved up one cell, not to the top.
    assert_eq!(world.get(0, 4), Some(Material::Water));
    assert_eq!(world.get(0, 0), Some(Material::Sand));
}

#[test]
fn water_splashes_sideways_when_there_is_room() {
    // . S .     S = sand falling onto W = water in a 1-wide dip in stone.
    // # W #     The water should splash up beside the sand, not into
    //           the spot the sand just left.
    let mut world = World::new(3, 2);
    world.set(1, 0, Material::Sand);
    world.set(0, 1, Material::Stone);
    world.set(1, 1, Material::Water);
    world.set(2, 1, Material::Stone);
    run_until(&mut world, 1000, |w| w.get(1, 1) == Some(Material::Sand));
    assert_eq!(world.get(1, 0), Some(Material::Empty));
    let water_beside = [world.get(0, 0), world.get(2, 0)]
        .iter()
        .filter(|&&m| m == Some(Material::Water))
        .count();
    assert_eq!(water_beside, 1);
}

#[test]
fn water_spreads_flat() {
    // A 10-tall column of water in a 10-wide box should level out
    // into the bottom row.
    let mut world = World::new(10, 10);
    for y in 0..10 {
        world.set(0, y, Material::Water);
    }
    run(&mut world, 300);
    for x in 0..10 {
        assert_eq!(world.get(x, 9), Some(Material::Water), "column {x}");
    }
    assert_eq!(count(&world, Material::Water), 10);
}

/// The difference between the highest and lowest water level, over
/// all columns. 0 = perfectly flat.
fn water_level_difference(world: &World) -> usize {
    let heights: Vec<usize> = (0..world.width as i32)
        .map(|x| {
            (0..world.height as i32)
                .filter(|&y| world.get(x, y) == Some(Material::Water))
                .count()
        })
        .collect();
    heights.iter().max().unwrap() - heights.iter().min().unwrap()
}

#[test]
fn dropped_water_levels_out_and_settles() {
    // A 20x30 block of water dropped into a shallow pool.
    let mut world = World::new(120, 120);
    for x in 0..120 {
        for y in 110..120 {
            world.set(x, y, Material::Water);
        }
    }
    for x in 50..70 {
        for y in 10..40 {
            world.set(x, y, Material::Water);
        }
    }
    run(&mut world, 1000);
    assert!(water_level_difference(&world) <= 1);
    assert!(world.active_rects().is_empty(), "water is still moving");
}

#[test]
fn a_single_drop_comes_to_rest() {
    // A drop on a flat floor has nowhere lower to go, so it should stop
    // instead of wandering around forever.
    let mut world = World::new(100, 50);
    world.set(50, 10, Material::Water);
    run(&mut world, 300);
    assert!(world.active_rects().is_empty(), "the drop is still moving");
    assert_eq!(rows_of(&world, Material::Water), vec![49]);
}

#[test]
fn hard_landing_water_sometimes_splashes_up() {
    // Drop many single drops from high up onto the floor. Some of them
    // should bounce: they'd have negative velocity (flying upward).
    let mut world = World::new(400, 200);
    for x in (0..400).step_by(4) {
        world.set(x, 0, Material::Water);
    }
    let mut saw_splash = false;
    for _ in 0..200 {
        world.update();
        saw_splash |= world.cells.iter().any(|c| c.velocity < 0.0);
    }
    assert!(saw_splash);
}

// ----- Chunks and dirty rectangles -----

fn rect(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> CellRect {
    CellRect {
        min_x,
        min_y,
        max_x,
        max_y,
    }
}

#[test]
fn painting_wakes_only_the_area_around_it() {
    let mut world = World::new(256, 64); // 4 chunks side by side
    world.set(10, 10, Material::Sand);
    run(&mut world, 1);
    assert_eq!(world.active_rects(), vec![rect(9, 9, 11, 11)]);
}

#[test]
fn waking_crosses_chunk_borders() {
    // x = 64 is the first column of the second chunk, so its left
    // neighbor (x = 63) belongs to the first chunk.
    let mut world = World::new(256, 64);
    world.set(64, 10, Material::Stone);
    run(&mut world, 1);
    assert_eq!(
        world.active_rects(),
        vec![rect(63, 9, 63, 11), rect(64, 9, 65, 11)]
    );
}

#[test]
fn settled_sand_goes_to_sleep() {
    let mut world = World::new(128, 128);
    for y in 0..20 {
        for x in 60..70 {
            world.set(x, y, Material::Sand);
        }
    }
    run(&mut world, 500);
    assert!(world.active_rects().is_empty());
    assert_eq!(count(&world, Material::Sand), 200);
}

#[test]
fn sand_falls_through_several_chunks() {
    let mut world = World::new(4, 200); // 4 chunks stacked vertically
    world.set(1, 0, Material::Sand);
    run(&mut world, 250);
    assert_eq!(rows_of(&world, Material::Sand), vec![199]);
}

#[test]
fn water_flows_across_chunk_borders() {
    // A block of water straddling the border between chunk 0 and 1
    // should spread out into a single layer on the floor.
    let mut world = World::new(130, 10);
    for y in 0..8 {
        for x in 60..70 {
            world.set(x, y, Material::Water);
        }
    }
    run(&mut world, 500);
    let bottom_row = (0..130)
        .filter(|&x| world.get(x, 9) == Some(Material::Water))
        .count();
    assert_eq!(bottom_row, 80);
}

// --- Fire, gases and oil ---

/// Fills the rectangle from (x0, y0) to (x1, y1) (inclusive) with `material`.
fn fill(world: &mut World, x0: i32, y0: i32, x1: i32, y1: i32, material: Material) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            world.set(x, y, material);
        }
    }
}

#[test]
fn a_flame_burns_out() {
    let mut world = World::new(20, 40);
    world.set(10, 35, Material::Fire);
    run(&mut world, 120);
    assert_eq!(count(&world, Material::Fire), 0);
}

#[test]
fn a_flame_rises() {
    let mut world = World::new(20, 40);
    world.set(10, 35, Material::Fire);
    run(&mut world, 15);
    // Fire lives at least 20 steps, so it's still there.
    let rows = rows_of(&world, Material::Fire);
    assert_eq!(rows.len(), 1);
    assert!(rows[0] < 35, "the flame didn't move up");
}

#[test]
fn fire_spreads_through_wood_and_burns_it_up() {
    let mut world = World::new(60, 30);
    fill(&mut world, 5, 25, 54, 29, Material::Wood);
    world.ignite(5, 25);
    run_until(&mut world, 20_000, |w| {
        count(w, Material::Wood) == 0 && count(w, Material::Ember) == 0
    });
}

#[test]
fn fire_does_not_burn_stone_or_sand() {
    let mut world = World::new(30, 30);
    fill(&mut world, 0, 27, 29, 29, Material::Stone);
    fill(&mut world, 0, 26, 29, 26, Material::Sand);
    fill(&mut world, 5, 20, 25, 25, Material::Fire);
    run(&mut world, 300);
    assert_eq!(count(&world, Material::Stone), 90);
    assert_eq!(count(&world, Material::Sand), 30);
}

#[test]
fn water_puts_out_burning_wood() {
    let mut world = World::new(10, 10);
    // Burning wood and water, side by side on the floor, held by stone.
    world.set(4, 9, Material::Wood);
    world.ignite(4, 9);
    world.set(5, 9, Material::Water);
    world.set(6, 9, Material::Stone);
    world.set(3, 9, Material::Stone);
    run(&mut world, 3);
    assert_eq!(count(&world, Material::Ember), 0);
    assert_eq!(count(&world, Material::Wood), 1, "the wood should be left");
}

#[test]
fn fire_turns_some_water_into_steam() {
    let mut world = World::new(40, 30);
    fill(&mut world, 0, 25, 39, 29, Material::Water);
    // A blanket of fire right on top of the water.
    fill(&mut world, 0, 23, 39, 24, Material::Fire);
    run(&mut world, 5);
    assert!(count(&world, Material::Steam) > 0);
}

#[test]
fn smoke_rises_and_fades_away() {
    let mut world = World::new(20, 60);
    world.set(10, 55, Material::Smoke);
    run(&mut world, 60);
    // Smoke lives at least 120 steps.
    let rows = rows_of(&world, Material::Smoke);
    assert_eq!(rows.len(), 1);
    assert!(
        rows[0] < 40,
        "smoke should have risen, is at row {}",
        rows[0]
    );
    run(&mut world, 300);
    assert_eq!(count(&world, Material::Smoke), 0);
    run(&mut world, 5);
    assert!(world.active_rects().is_empty(), "nothing left to simulate");
}

#[test]
fn steam_turns_into_water_or_disappears() {
    let mut world = World::new(30, 30);
    fill(&mut world, 5, 20, 25, 25, Material::Steam);
    run(&mut world, 400);
    assert_eq!(count(&world, Material::Steam), 0);
    let water = count(&world, Material::Water);
    // 126 steam cells, about 40% of them condense.
    assert!(water > 10 && water < 110, "{water} drops of water");
}

#[test]
fn gas_bubbles_up_through_water() {
    let mut world = World::new(10, 30);
    fill(&mut world, 0, 15, 9, 29, Material::Water);
    world.set(5, 29, Material::Water); // already water, does nothing
    // Replace one water cell at the bottom with smoke.
    let index = world.index(5, 29);
    world.cells[index] = Cell::new(Material::Smoke, 0, 0);
    world.wake_around(5, 29);
    run_until(&mut world, 200, |w| {
        rows_of(w, Material::Smoke).first().is_some_and(|&y| y < 15)
    });
    assert_eq!(count(&world, Material::Water), 149, "no water was lost");
}

#[test]
fn sand_falls_through_smoke() {
    let mut world = World::new(10, 30);
    fill(&mut world, 0, 10, 9, 20, Material::Smoke);
    world.set(5, 0, Material::Sand);
    // (It may drift sideways a little on the way down.)
    run_until(&mut world, 100, |w| rows_of(w, Material::Sand) == vec![29]);
}

#[test]
fn oil_floats_on_water() {
    let mut world = World::new(20, 30);
    // Oil at the bottom, water on top of it: they have to swap.
    fill(&mut world, 0, 25, 19, 29, Material::Oil);
    fill(&mut world, 0, 20, 19, 24, Material::Water);
    run_until(&mut world, 3000, |w| {
        let lowest_oil = rows_of(w, Material::Oil).into_iter().max().unwrap();
        let highest_water = rows_of(w, Material::Water).into_iter().min().unwrap();
        lowest_oil < highest_water
    });
    assert_eq!(count(&world, Material::Oil), 100);
    assert_eq!(count(&world, Material::Water), 100);
}

#[test]
fn burning_oil_burns_up() {
    let mut world = World::new(30, 30);
    fill(&mut world, 0, 25, 29, 29, Material::Oil);
    world.ignite(15, 25);
    run_until(&mut world, 5000, |w| count(w, Material::Oil) == 0);
}

/// True if the cell at (x, y) touches empty space or a gas.
fn touches_air(world: &World, x: i32, y: i32) -> bool {
    (-1..=1).any(|dy| (-1..=1).any(|dx| world.is_open(x + dx, y + dy)))
}

#[test]
fn wood_burns_from_the_outside_in() {
    let mut world = World::new(60, 60);
    fill(&mut world, 20, 30, 39, 59, Material::Wood);
    world.ignite(20, 30); // the top-left corner
    assert_eq!(count(&world, Material::Ember), 1);
    for step in 0..1500 {
        world.update();
        // Burning wood is always on the surface, never inside the block.
        for y in 0..60 {
            for x in 0..60 {
                if world.get(x, y) == Some(Material::Ember) {
                    assert!(
                        touches_air(&world, x, y),
                        "({x}, {y}) burns inside the block, step {step}"
                    );
                }
            }
        }
    }
    // The block is 20 cells wide, so its middle takes long to reach.
    assert_eq!(world.get(30, 50), Some(Material::Wood));
}

#[test]
fn painting_fire_only_lights_the_surface() {
    let mut world = World::new(30, 30);
    fill(&mut world, 5, 10, 24, 29, Material::Wood);
    // Like the fire brush: try to light a whole patch, inside included.
    for y in 10..20 {
        for x in 5..25 {
            world.ignite(x, y);
        }
    }
    // Only the top row and the two side columns of that patch touch air.
    assert_eq!(count(&world, Material::Ember), 20 + 9 + 9);
}

#[test]
fn water_puts_out_a_burning_block() {
    // The block fills the world's whole width, so only its top is exposed.
    let mut world = World::new(20, 40);
    fill(&mut world, 0, 30, 19, 39, Material::Wood);
    for x in 0..20 {
        world.ignite(x, 30);
    }
    run(&mut world, 60);
    assert!(count(&world, Material::Ember) > 0, "it should be burning");

    fill(&mut world, 0, 5, 19, 15, Material::Water);
    run(&mut world, 300);
    assert_eq!(count(&world, Material::Ember), 0);
    assert_eq!(count(&world, Material::Fire), 0);
    // Only the top layer or so burned away.
    let wood = count(&world, Material::Wood);
    assert!(wood >= 170, "only {wood} of 200 wood cells left");
}

/// Sets a whole row of a small world to `material`.
fn fill_row(world: &mut World, y: i32, material: Material) {
    for x in 0..world.width as i32 {
        world.set(x, y, material);
    }
}

#[test]
fn grass_burns_off_and_leaves_bare_earth() {
    let mut world = World::new(40, 20);
    for y in 9..=11 {
        fill_row(&mut world, y, Material::Grass);
    }
    fill_row(&mut world, 12, Material::Earth);
    // Lit at one end. Chance decides how far one fire gets, so whatever is
    // still standing at the left is lit again now and then.
    for step in 0..6000 {
        if step % 200 == 0
            && let Some(x) =
                (0..40).find(|&x| (9..=11).any(|y| world.get(x, y) == Some(Material::Grass)))
        {
            for y in 9..=11 {
                world.ignite(x, y);
            }
        }
        world.update();
    }
    for x in 0..40 {
        for y in 9..=11 {
            assert_ne!(world.get(x, y), Some(Material::Grass), "({x}, {y})");
        }
        assert_eq!(world.get(x, 12), Some(Material::Earth));
    }
}

#[test]
fn solids_are_lit_from_above() {
    let mut world = World::new(20, 20);
    for y in 8..=12 {
        fill_row(&mut world, y, Material::Stone);
    }
    let brightness = |y: i32| {
        (0..20)
            .map(|x| {
                world.color_at(x, y)[..3]
                    .iter()
                    .map(|&c| c as u32)
                    .sum::<u32>()
            })
            .sum::<u32>()
    };
    assert!(brightness(8) > brightness(10), "the top edge is lighter");
    assert!(brightness(12) < brightness(10), "the bottom edge is darker");
}

#[test]
fn wood_keeps_its_grain_when_it_burns_and_is_put_out() {
    let mut world = World::new(20, 20);
    world.set_shaded(5, 5, Material::Wood, 4);
    world.ignite(5, 5);
    assert_eq!(world.get(5, 5), Some(Material::Ember));
    world.transform(5, 5, Material::Wood);
    assert_eq!(world.cell(5, 5).unwrap().shade, 4);
}
