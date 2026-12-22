# Physics Game: project context

## What we're building
A 2D pixel-art physics game for macOS, inspired by Noita (falling-sand simulation:
every pixel is a material that can fall, flow, burn and be destroyed) and Teardown
(destructible objects that break into physically simulated pieces). It will have a
sandbox mode where you paint materials and destroy things.

## Decisions so far
- **Language/framework:** Rust + macroquad (window, input, drawing). No Unity, no C++.
  - Reasons: everything is text files and `cargo run` builds it, fast native code on
    Apple Silicon, and the compiler catches mistakes early.
  - `rapier2d` for rigid-body physics, `kira` for sound (macroquad's own audio
    plays sounds 0.1 to 0.2 seconds late).
- **The developer is new to Rust (and to C#/C++).** They are comfortable with TypeScript.
  Explain Rust concepts briefly when they come up, and keep the code simple and readable.
- **Target:** macOS (Apple Silicon).

## Architecture
1. **Cell grid:** one flat array; each cell holds a material ID plus a little state
   (pattern shade, velocity, lifetime). Update from the bottom row up and
   alternate left/right scan direction each frame, so nothing drifts to one side.
   - Falling cells have a velocity (gravity, random rounding, slight air drift), so
     clumps loosen into single grains instead of falling as blocks.
   - Sand: falls, then diagonal down; sinks through water with a per-step chance.
   - Water: falls; on hard landings splashes up or gets sideways momentum (waves);
     flows toward the nearest lower spot along the surface; simplified pressure
     (`level_out`) moves water from the top of a body to its edge. Tuning constants
     are at the top of each file in `src/world/`.
   - Oil: a liquid lighter than water (floats on it); burns.
   - Stone, wood: static. Wood catches fire and becomes an ember (burning wood).
     Only flammable cells touching air (empty or gas) catch fire, so wood burns
     from the outside in and water can always reach the burning part.
   - Earth: static like stone but soft (hardness 2). Grass: thin, static, burns
     straight to flames and leaves the earth bare. TNT and metal:
     only as parts of objects (see Objects), not in the picker; metal can't
     be broken (`is_breakable`). All materials that hold
     together are listed in `Material::STRUCTURE`.
   - Gases (smoke, steam, and flames, which count as gas) rise and pass through
     liquids; falling things pass through them. Fire, embers, smoke and steam
     have a `life` that counts down; then they turn into smoke / nothing (steam
     sometimes condenses back into water). Water puts out fire and partly turns
     into steam.
   - Code: `src/world/mod.rs` holds the grid and moving cells; one file per topic
     (falling, sand, liquid, fire, gas) plus `tests.rs`.
2. **Rendering:** write the grid into one image/texture each frame and draw it scaled
   up with nearest-neighbor filtering for the pixel look. The look is all code,
   no image files (except the logo):
   - `Material::palette`: 6 fixed colors per material, dark to light.
   - `src/pattern.rs`: which of the 6 a cell gets, by position (rock, bricks,
     planks, earth...). Stored in `Cell::shade` when the cell is created and
     carried along, so moving objects keep their pattern. Liquids look it up
     by position on each draw instead. In maps, `fill` lines planks up with
     the rectangle's long side and makes stone a brick wall.
   - `src/world/look.rs`: light edge below air, dark edge above air, surface
     line on liquids, fire/ember colors by `life`, blades of grass (drawn
     only). It may only look at direct neighbors, or chunk borders go stale.
   - `src/noise.rs`: `hash` and `noise`, the same for the same position.
3. **Chunks** (64×64) with dirty rectangles: only cells near recent changes are
   simulated; when water moves, its whole row and the row above are woken, because
   water reacts to changes far along the surface. Camera with pan/zoom.
4. **Modes and player:** an Esc menu switches between sandbox (painting) and game
   mode. The player (`src/player.rs`) is a box that moves freely and collides with
   solid cells; it walks up small steps and climbs out when buried. Right mouse =
   jetpack. The player has weight (density 0.85: floats in water, sinks in
   oil). The world knows the player's cells (`set_player_area`) and liquids
   can't move into them (`is_open_for`, `can_move_to`); liquid the player
   moves into is pushed into cells they left (if under the surface) or onto
   the surface beside them. Lift comes from the liquid level beside the
   player, like loose objects. Standing on a loose object pushes it down
   through `body_hits` (weight per step, plus a push on landing). Weapons (`src/weapons.rs`): gun, flamethrower, water hose,
   grenade, keys 1-4.
   **Particles** (`src/particles.rs`) fly freely (bullets, flames, drops, chips,
   sparks) and only change the grid when they hit something. Bullets break cells
   and lose power by material hardness (sand 1, wood 3, stone 6).
   Chips become rubble only on static ground; anywhere else they bounce off or
   vanish. (Stuck in the air, they'd hold up falling pieces.)
5. **Loose objects** (`src/bodies.rs`, rapier2d): structure (stone, wood, ember)
   stays put while connected to a world edge (floor, sides, top). When structure
   cells are destroyed, the world records them; a flood fill around each cut
   finds the pieces. Unconnected pieces become rigid bodies; if no piece is
   connected, the biggest stays. That's decided for all cuts of a step that
   share pieces together, because an explosion makes many cuts at once. A body keeps its cells on its own little grid;
   each step its cells are lifted out of the grid, rapier moves it, and they are
   written back rotated (cells carry a `body` id). Lost cells → the body is
   rebuilt and splits into connected pieces. Physics shapes are greedy
   rectangles (per material, for weight); the static ground is rebuilt per
   chunk near bodies when its solid version changes. Buoyancy: one liquid
   surface level per body (`World::liquid_beside`: a few columns beside it;
   columns where the liquid ends under something solid only count if no
   column shows open liquid), and each cell
   counts by its exact rotated position below it. Liquid a body pushes
   aside goes into the cells it left if they're under the surface, else on
   top of the liquid beside it. rapier keeps forces *and* torques until
   cleared: reset both every step. No stress yet (only cut-off pieces
   fall); bodies don't push the player sideways (the player climbs out if
   a body moves into them).
6. **Menus and maps:** `src/menu.rs` has three screens (main menu: Game /
   Sandbox; map picker; pause menu on Esc: Resume / Restart / Main menu).
   The main menu and map picker show the logo (`Logo` in `menu.rs`, built
   into the program from `assets/logo_1x.png`, scaled by whole pixels).
   The Dock icon (`src/icon.rs`) comes from `assets/break-apart-icon-1024.png`.
   Until something is chosen, `mode` is `None` and `TITLE_MAP` is the scenery.
   `Mode` is `Sandbox` (building), `SandboxGame` (playing in the painted
   world; `P`, the Play button or the pause menu toggle it, see
   `toggle_sandbox_game`) or `Game(Map)`. Sandbox starts with an empty world.
   Maps (`src/maps/`, one file each: `cave.rs`, `fortress.rs`) are built in
   code and fixed: the only "randomness" is `src/noise.rs`, which is the
   same for the same position. `Map::build` returns the spawn point and clears
   `removed_structure`, so building isn't treated as cuts. Pools are filled
   with `fill_pool` (all connected empty space below a level), so they're at
   rest. Everything that holds together must be connected to a world edge, or it
   hangs in the air (a test checks this): a door or window mustn't cut a
   tower off completely. `cargo test save_map_pictures -- --ignored` writes
   PNGs of the maps into `target/`.
7. **Backgrounds** (`src/background/`): empty cells are drawn
   transparent (smoke/steam fade by alpha). Behind the world is a plain color
   (sandbox) or a stack of `Layer` pictures made in code at startup
   (`sky.rs`: dithered bands and two drifting cloud layers; `cave.rs`: a dim
   wall with openings and dripstones, a darker one behind). Each layer has a
   `speed` (parallax: 1 = moves with the world, 0 = stands still) and is
   clipped to the world. Pictures that don't repeat must be `covering_size`.
   `as_pixels` (tests only) puts the same layers into the map pictures.
8. **Explosions** (`src/explosions.rs`): `World::fuses` holds explosions about
   to happen (from grenades and `World::detonate`, which turns a box of
   TNT into flames; more TNT = bigger radius). Each sends out rays
   that lose power per cell by hardness; first all rays are followed, then the
   cells change. Finished ones go into `World::blasts`, and `main.rs` lets them
   push bodies and the player and shake the camera.
9. **Sound** (`src/sound/`): the simulation only calls
   `world.noises.add(Sound, position, strength)`; noises of one kind add up
   to one. `Speaker` (in `main.rs`) plays them by distance and side.
   Ongoing sounds (fire, jetpack...) must be added every step. `synth.rs`
   makes all waves in code at startup. No sound output = silent game.
   A new sound needs: the enum, `ALL`, `volume`, and its wave in `synth.rs`.
10. **Objects** (`src/objects.rs`): a library (box, TNT, barrel, plank,
   block). Each is a picture (text, one digit = one shade) of one material;
   the material decides how it behaves. `World::place_object` checks for room
   and notes it down, and `Bodies::update` makes it a loose object. So after
   `Map::build`, run `bodies.update` once. Maps use `put_objects` (stacks, on
   the flattest floor nearby). Decided: things like TNT are objects, not
   materials to paint with.
11. **Later:** heat/temperature.

## Roadmap
- [x] **Step 1:** window + pixel grid, material picker (sand, water, stone, eraser),
      paint with the mouse, sand falls and water flows correctly.
- [x] Step 2: chunks/dirty rects for a bigger world.
- [x] Step 3: fire, smoke/gas, material reactions.
- [x] Step 4: player + camera, shooting that destroys pixels.
- [x] Step 5: rigid bodies made of pixels that break apart (rapier2d).
- [x] Step 6: main menu, map picker and two maps.
- [x] Explosions and sound.
- [ ] Step 7: sandbox tools (brush size, spawn objects, pause/step, save/load).

## To do
- [x] Wood falling into oil swirled instead of settling. Cause: buoyancy
      torques were never cleared (`reset_torques`), so they added up. Fixed,
      plus smoother buoyancy (see Architecture 5).
- [ ] A very thin, wide wooden plank (e.g. 30×3) in water still bobs up and
      down (~25 cells/s) instead of settling. The water level beside it
      lags behind its movement, a row at a time. Oil and thicker pieces settle.
- [x] Add weight to the player: pushes liquids aside, floats in water,
      sinks in oil, presses loose objects down.
- [ ] The test `standing_on_a_floating_plank_pushes_it_down` fails about 1 run
      in 10 (chance in the water simulation; maybe the bobbing above).
      Only together with the other tests (they share the random numbers).
      `burning_oil_burns_up` failed once in 200 runs, too.
- [ ] The player doesn't ride along on a moving loose object (a drifting
      plank moves away under their feet).
- [x] **Graphics: retro pixel-art look.** Decided: everything drawn in code
      (no image files), a rich palette close to 16-bit (6 shades per
      material), earth is solid like stone, grass burns and leaves bare earth.
  - [x] Material patterns, light and dark edges, bright liquid surface, earth
        and grass (see Architecture 2).
  - [x] Backgrounds in layers (parallax): clouds behind the fortress, dim
        rock walls in the cave (see Architecture 7).
  - [x] The player as an animated pixel-art miner (`src/figure.rs`: pictures
        as text, one letter per pixel; `Player::pose` picks the legs; the
        weapon is turned toward the aim on the figure's pixel grid).
        `cargo test save_figure -- --ignored` saves all poses to `target/`.

## Reference
Petri Purho's GDC 2019 talk "Exploring the Tech and Design of Noita" explains these
systems (falling sand, chunks, multithreading, pixel rigid bodies).
