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
  - Later: `rapier2d` for rigid-body physics.
- **The developer is new to Rust (and to C#/C++).** They are comfortable with TypeScript.
  Explain Rust concepts briefly when they come up, and keep the code simple and readable.
- **Target:** macOS (Apple Silicon).

## Architecture
1. **Cell grid:** one flat array; each cell holds a material ID plus a little state
   (color variation, later temperature/lifetime). Update from the bottom row up and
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
   - Gases (smoke, steam, and flames, which count as gas) rise and pass through
     liquids; falling things pass through them. Fire, embers, smoke and steam
     have a `life` that counts down; then they turn into smoke / nothing (steam
     sometimes condenses back into water). Water puts out fire and partly turns
     into steam.
   - Code: `src/world/mod.rs` holds the grid and moving cells; one file per topic
     (falling, sand, liquid, fire, gas) plus `tests.rs`.
2. **Rendering:** write the grid into one image/texture each frame and draw it scaled
   up with nearest-neighbor filtering for the pixel look.
3. **Chunks** (64×64) with dirty rectangles: only cells near recent changes are
   simulated; when water moves, its whole row and the row above are woken, because
   water reacts to changes far along the surface. Camera with pan/zoom.
4. **Modes and player:** an Esc menu switches between sandbox (painting) and game
   mode. The player (`src/player.rs`) is a box that moves freely and collides with
   solid cells; it walks up small steps and climbs out when buried. Right mouse =
   jetpack. Weapons (`src/weapons.rs`): gun, flamethrower, water hose, keys 1-3.
   **Particles** (`src/particles.rs`) fly freely (bullets, flames, drops, chips,
   sparks) and only change the grid when they hit something. Bullets break cells
   and lose power by material hardness (sand 1, wood 3, stone 6).
5. **Loose objects** (`src/bodies.rs`, rapier2d): structure (stone, wood, ember)
   stays put while connected to a world edge (floor, sides, top). When structure
   cells are destroyed, the world records them; a flood fill around each cut
   finds the pieces. Unconnected pieces become rigid bodies; if no piece is
   connected, the biggest stays. A body keeps its cells on its own little grid;
   each step its cells are lifted out of the grid, rapier moves it, and they are
   written back rotated (cells carry a `body` id). Lost cells → the body is
   rebuilt and splits into connected pieces. Physics shapes are greedy
   rectangles (per material, for weight); the static ground is rebuilt per
   chunk near bodies when its solid version changes. Buoyancy per row in liquid.
   No stress yet (only cut-off pieces fall); bodies don't push the player.
6. **Later:** heat/temperature, explosions.

## Roadmap
- [x] **Step 1:** window + pixel grid, material picker (sand, water, stone, eraser),
      paint with the mouse, sand falls and water flows correctly.
- [x] Step 2: chunks/dirty rects for a bigger world.
- [x] Step 3: fire, smoke/gas, material reactions.
- [x] Step 4: player + camera, shooting that destroys pixels.
- [x] Step 5: rigid bodies made of pixels that break apart (rapier2d).
- [ ] Step 6: sandbox tools (brush size, spawn objects, pause/step, save/load).

## To do
- [ ] Look at the physics of wood falling into oil: the wood swirls around
      instead of settling. (Noticed by the user after step 5.) Likely places:
      buoyancy and liquid drag in `src/bodies.rs` (oil weighs 0.8, wood 0.55),
      and displaced oil being moved around the object.

## Reference
Petri Purho's GDC 2019 talk "Exploring the Tech and Design of Noita" explains these
systems (falling sand, chunks, multithreading, pixel rigid bodies).
