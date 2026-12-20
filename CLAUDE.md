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

## Architecture (planned)
1. **Cell grid:** one flat array; each cell holds a material ID plus a little state
   (color variation, later temperature/lifetime). Update from the bottom row up and
   alternate left/right scan direction each frame, so nothing drifts to one side.
   - Sand: down, then diagonal down.
   - Water: down, diagonal, then sideways.
   - Stone: static.
2. **Rendering:** write the grid into one image/texture each frame and draw it scaled
   up with nearest-neighbor filtering for the pixel look.
3. **Later:** chunks with dirty rectangles (only update active areas), fire/heat/gas
   and reactions, rigid bodies made of pixels (outline via marching squares → physics
   shape, break apart by flood fill), a player character that collides with the grid,
   and shooting/explosions.

## Roadmap
- [x] **Step 1:** window + pixel grid, material picker (sand, water, stone, eraser),
      paint with the mouse, sand falls and water flows correctly.
- [ ] Step 2: chunks/dirty rects for a bigger world.
- [ ] Step 3: fire, smoke/gas, material reactions.
- [ ] Step 4: player + camera, shooting that destroys pixels.
- [ ] Step 5: rigid bodies made of pixels that break apart (rapier2d).
- [ ] Step 6: sandbox tools (brush size, spawn objects, pause/step, save/load).

## Reference
Petri Purho's GDC 2019 talk "Exploring the Tech and Design of Noita" explains these
systems (falling sand, chunks, multithreading, pixel rigid bodies).
