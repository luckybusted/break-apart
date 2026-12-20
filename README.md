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

## Controls

| Input                    | Action                                          |
| ------------------------ | ----------------------------------------------- |
| Left mouse button        | Paint the selected material                     |
| Right mouse button       | Erase                                           |
| `1` `2` `3` `4`          | Select sand, water, stone or eraser             |
| Click a toolbar button   | Select that material (top-left corner)          |
| `W` `A` `S` `D` / arrows | Move the camera                                 |
| Scroll wheel / trackpad  | Zoom in and out (toward the mouse pointer)      |
| `G`                      | Show or hide the chunk debug view               |
| `C`                      | Clear the world                                 |

Painting only fills empty cells, so painting water over stone leaves the
stone alone. The eraser removes anything.

## Materials

| Material | Behavior                                                           |
| -------- | ------------------------------------------------------------------ |
| Sand     | Falls faster and faster, loosening into single grains as it drops. Slides diagonally into piles. Sinks slowly through water, grain by grain. |
| Water    | Falls, and splashes and makes waves when it lands hard. Flows toward the lowest point it can reach and quickly settles into a flat surface. Makes way when sand sinks into it. |
| Stone    | Never moves. Use it to build walls and containers.                 |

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
| `src/main.rs`     | Window, main loop, input, painting, toolbar and debug drawing |
| `src/world.rs`    | The cell grid and the simulation rules (plus their tests)    |
| `src/chunk.rs`    | Chunks and dirty rectangles: which areas need simulating     |
| `src/material.rs` | The materials and their colors and properties                |
| `src/camera.rs`   | Camera position, zoom and screen/world coordinate conversion |

## Roadmap

- [x] Step 1: pixel grid, material picker, painting, falling sand and flowing water
- [x] Step 2: chunks with dirty rectangles for a bigger world, camera
- [ ] Step 3: fire, smoke/gas, material reactions
- [ ] Step 4: player and camera following, shooting that destroys pixels
- [ ] Step 5: rigid bodies made of pixels that break apart (rapier2d)
- [ ] Step 6: sandbox tools (brush size, spawn objects, pause/step, save/load)

## Credits

Inspired by Noita and Teardown. Petri Purho's GDC 2019 talk "Exploring the Tech
and Design of Noita" explains the falling-sand, chunk and rigid-body techniques.
