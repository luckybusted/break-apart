# Break Apart

A 2D pixel physics sandbox for macOS, written in Rust with
[macroquad](https://macroquad.rs). Every pixel is a material that falls, flows
or stays put, in the style of falling-sand games. You paint sand, water and
stone with the mouse and watch them interact.

The long-term goal is a game with fire, explosions and destructible objects that
break into physically simulated pieces. See [Roadmap](#roadmap).

## Requirements

- macOS (developed on Apple Silicon)
- Rust 1.88 or newer. Install it with [rustup](https://rustup.rs):

  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

No other setup is needed. Cargo downloads the dependencies on the first build.

## Running the game

```sh
cargo run
```

This builds the game (the first build takes a minute) and opens a window.

For the fastest version, build with full optimizations:

```sh
cargo run --release
```

`cargo run` is already optimized enough to run smoothly. `--release` is only
worth it for very busy scenes. The game has no command-line options.

## Modes

The game starts with a menu. Press `Esc` at any time to open it again and
switch between the two modes. Everything stands still while the menu is open.

- **Sandbox:** paint materials into the world with the mouse.
- **Game:** play as a little figure that runs, flies and shoots. The world
  you built in the sandbox stays, so you can build something and then
  destroy it.

## Game controls

| Input                    | Action                                          |
| ------------------------ | ----------------------------------------------- |
| `A` `D` / arrows         | Run left and right (walks up small steps)       |
| `W` / `Space` / up arrow | Jump                                            |
| Right mouse button       | Fly (jetpack): hold to rise, let go to come down |
| Left mouse button        | Shoot toward the crosshair                      |
| `1` `2` `3`              | Choose a weapon                                 |
| Scroll wheel / trackpad  | Zoom in and out                                 |

The camera follows the player, and the player faces where you aim.

| Weapon       | What it does                                                    |
| ------------ | --------------------------------------------------------------- |
| Gun          | Bullets that break what they hit. They dig deep into sand, less into wood, and only chip stone (with sparks). Broken pieces fly off and land as rubble. Bullets pass through water. |
| Flamethrower | Sprays flames that set wood and oil on fire. Water puts them out. |
| Water hose   | Sprays water that lands as normal water. Puts out fires.        |

## Sandbox controls

| Input                    | Action                                          |
| ------------------------ | ----------------------------------------------- |
| Left mouse button        | Paint the selected material                     |
| Right mouse button       | Erase                                           |
| `1` to `9`               | Select a material (in toolbar order; 9 = eraser) |
| Click a toolbar button   | Select that material (top-left corner)          |
| `W` `A` `S` `D` / arrows | Move the camera                                 |
| Scroll wheel / trackpad  | Zoom in and out (toward the mouse pointer)      |
| `G`                      | Show or hide the chunk debug view               |
| `C`                      | Clear the world                                 |

Painting only fills empty cells, so painting water over stone leaves the
stone alone. The eraser removes anything. Painting fire over wood or oil sets
it on fire.

## Materials

| Material | Behavior                                                           |
| -------- | ------------------------------------------------------------------ |
| Sand     | Falls faster and faster, loosening into single grains as it drops. Slides diagonally into piles. Sinks slowly through water, grain by grain. |
| Water    | Falls, and splashes and makes waves when it lands hard. Flows toward the lowest point it can reach and quickly settles into a flat surface. Makes way when sand sinks into it. Puts out fire, and partly boils into steam doing so. |
| Oil      | A liquid that floats on water. Catches fire very easily and burns up quickly. |
| Stone    | Never moves and doesn't burn. Use it to build walls and containers. |
| Wood     | Never moves. Catches fire from flames next to it, but only on its surface: fire needs air, so it eats into wood from the outside, layer by layer. Burning wood glows, sends up flames and spreads the fire. Water puts it out. |
| Fire     | Flickers upward and burns out quickly, often leaving smoke. Sets wood and oil next to it on fire. |
| Smoke    | Rises and drifts, bubbles up through liquids, and fades away.     |
| Steam    | Rises like smoke. When it fades, some of it turns back into water and rains down. |

## Chunk debug view

Press `G` to see how the simulation saves work. The world (1024 × 576 cells)
is split into chunks of 64 × 64 cells, shown as a grid. Only cells inside the
**red rectangles** are simulated: the areas where something moved in the last
step. Everything else is asleep and costs nothing. The line above the help text
shows how many cells and chunks are being simulated right now.

## Running the tests

```sh
cargo test
```

The tests check the simulation rules: for example, that sand piles up correctly,
water levels out, and settled areas go to sleep.

## Project structure

| File              | Contents                                                     |
| ----------------- | ------------------------------------------------------------ |
| `src/main.rs`     | Window, main loop, switching modes, drawing                  |
| `src/menu.rs`     | The Esc menu: choose sandbox or game mode                    |
| `src/sandbox.rs`  | Sandbox mode: material picker and painting                   |
| `src/player.rs`   | The player: running, jumping, flying, collision with the world |
| `src/weapons.rs`  | The three weapons                                            |
| `src/particles.rs` | Bullets, flames, water drops, chips and sparks flying freely |
| `src/world/mod.rs`     | The cell grid, chunk waking and moving cells around      |
| `src/world/falling.rs` | Gravity: falling and flying up (splashes)                |
| `src/world/sand.rs`    | Sand                                                     |
| `src/world/liquid.rs`  | Water and oil: flowing, waves and pressure               |
| `src/world/fire.rs`    | Fire, burning wood, and what fire does to its neighbors  |
| `src/world/gas.rs`     | Smoke and steam                                          |
| `src/world/tests.rs`   | Tests for the simulation                                 |
| `src/chunk.rs`    | Chunks and dirty rectangles: which areas need simulating     |
| `src/material.rs` | The materials and their colors and properties                |
| `src/camera.rs`   | Camera position, zoom and screen/world coordinate conversion |

## Roadmap

- [x] Step 1: pixel grid, material picker, painting, falling sand and flowing water
- [x] Step 2: chunks with dirty rectangles for a bigger world, camera
- [x] Step 3: fire, smoke/gas, material reactions
- [x] Step 4: player and camera following, shooting that destroys pixels
- [ ] Step 5: rigid bodies made of pixels that break apart (rapier2d)
- [ ] Step 6: sandbox tools (brush size, spawn objects, pause/step, save/load)

## Credits

Inspired by Noita and Teardown. Petri Purho's GDC 2019 talk "Exploring the Tech
and Design of Noita" explains the falling-sand, chunk and rigid-body techniques.
