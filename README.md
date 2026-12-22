<h1 align="center">
  <img src="assets/break-apart-logo.png" alt="Break Apart" width="676">
</h1>

A 2D pixel-art physics game for macOS, written in Rust with
[macroquad](https://macroquad.rs). Every pixel is a material that can fall,
flow, burn or be destroyed. Explore a cave or a wooden fortress as a miner with
a jetpack, shoot, burn and blow everything apart, or build your own world in the
sandbox and play in it.

See the [Roadmap](#roadmap) for what's done and what's next.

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

## Modes and menus

The game starts with the main menu: the logo in front of the wooden fortress.
Choose a mode:

- **Game:** pick a map, then play as a little figure that runs, flies and
  shoots.
- **Sandbox:** paint materials and place objects in an empty world. Going
  back to the sandbox later keeps what you built there.

- **Playing in the sandbox:** press `P` (or click **Play** below the toolbar)
  to drop the player into the world you built, and `P` again to go back to
  building. Whatever you destroyed while playing stays destroyed.

Press `Esc` while playing to pause. The pause menu can resume, restart the
map (in the sandbox: clear the world), or go back to the main menu. `Esc`
always goes one step back. Everything stands still while a menu is open.

## Maps

| Map             | What's there                                                    |
| --------------- | --------------------------------------------------------------- |
| Cave            | Dark rock with chambers and tunnels: a lake with a wooden walkway, a pool of water, a pool of oil, a sandy floor, old wooden supports, and sand hidden in the ceilings (shoot the rock below it). Miners left boxes, barrels and TNT behind. |
| Wooden fortress | Two towers, a hall with oil barrels and a keep, standing on a stone foundation among grassy hills under a blue sky. A water moat with a drawbridge lies in front. Shoot it apart, burn it down, or shoot the TNT inside. |

The maps are built in code and are the same every time you load them.

## Game controls

| Input                    | Action                                          |
| ------------------------ | ----------------------------------------------- |
| `A` `D` / arrows         | Run left and right (walks up small steps)       |
| `W` / `Space` / up arrow | Jump; in water or oil: swim up                  |
| Right mouse button       | Fly (jetpack): hold to rise, let go to come down |
| Left mouse button        | Shoot toward the crosshair                      |
| `1` to `4`               | Choose a weapon                                 |
| Scroll wheel / trackpad  | Zoom in and out                                 |
| `M`                      | Sound on or off (works everywhere)              |

The camera follows the player, and the player faces where you aim.

The player has weight. They push water and oil aside (jump in and the level
rises), float in water with their head above the surface, and sink slowly in
oil. Standing on a loose object pushes it down: a floating plank dips under
you, and landing on one gives it a shove.

| Weapon       | What it does                                                    |
| ------------ | --------------------------------------------------------------- |
| Gun          | Bullets that break what they hit. They dig deep into sand and earth, less into wood, and only chip stone (with sparks). Broken pieces fly off and land as rubble. Bullets pass through water. |
| Flamethrower | Sprays flames that set wood, oil and grass on fire. Water puts them out. |
| Water hose   | Sprays water that lands as normal water. Puts out fires.        |
| Grenade      | Flies in an arc, bounces, and explodes after a good second. |

## Sandbox controls

| Input                    | Action                                          |
| ------------------------ | ----------------------------------------------- |
| Left mouse button        | Paint the selected material, or place the selected object |
| Right mouse button       | Erase                                           |
| `1` to `7`               | Select a material (in toolbar order)            |
| `O`                      | Select an object; press again for the next one  |
| `E`                      | Select the eraser                               |
| Click a toolbar button   | Select that material or object (top-left corner) |
| `W` `A` `S` `D` / arrows | Move the camera                                 |
| Scroll wheel / trackpad  | Zoom in and out (toward the mouse pointer)      |
| `G`                      | Show or hide the chunk debug view               |
| `P`                      | Play in your world; press again to build        |
| `C`                      | Clear the world                                 |

Painting only fills empty cells, so painting water over stone leaves the
stone alone. The eraser removes anything. To set things on
fire, press `P` and use the flamethrower.

## Materials

| Material | Behavior                                                           |
| -------- | ------------------------------------------------------------------ |
| Sand     | Falls faster and faster, loosening into single grains as it drops. Slides diagonally into piles. Sinks slowly through water, grain by grain. |
| Water    | Falls, and splashes and makes waves when it lands hard. Flows toward the lowest point it can reach and quickly settles into a flat surface. Makes way when sand sinks into it. Puts out fire, and partly boils into steam doing so. |
| Oil      | A liquid that floats on water. Catches fire very easily and burns up quickly. |
| Stone    | Stays where you paint it and doesn't burn. Use it to build walls and containers. Heavy: sinks in water. |
| Wood     | Stays where you paint it. Light: floats on water. Catches fire from flames next to it, but only on its surface: fire needs air, so it eats into wood from the outside, layer by layer. Burning wood glows, sends up flames and spreads the fire. Water puts it out. |
| Earth    | Stays where you paint it, like stone, but is much softer: bullets dig into it easily. Doesn't burn. |
| Grass    | A thin layer on top of earth. Catches fire easily; the fire runs along it and leaves the earth bare. |
| Fire     | Flickers upward and burns out quickly, often leaving smoke. Sets wood, oil and grass next to it on fire. |
| Smoke    | Rises and drifts, bubbles up through liquids, and fades away.     |
| Steam    | Rises like smoke. When it fades, some of it turns back into water and rains down. |

## Objects

Objects are placed as a whole, with one click. They're loose from the start:
they fall, tumble, can be stacked, and get pushed by shots and explosions. The
preview at the mouse turns red where there's no room.

| Object | Behavior                                                             |
| ------ | -------------------------------------------------------------------- |
| Box    | Wood: breaks, burns and floats.                                      |
| TNT    | Explodes when it's shot, catches fire, or is hit by an explosion.    |
| Barrel | Empty, made of metal: nothing breaks it, but it can be pushed around. Floats. |
| Plank  | A long piece of wood.                                                |
| Block  | Stone: heavy, sinks in water.                                        |

The maps use the same objects.

## Breaking things apart

Stone, wood, earth and grass stay exactly where you paint them, even floating in the sky.
They only fall when a piece gets cut off, by shooting, erasing or burning:

- A piece that is still connected to the floor, the left or right edge, or
  the top of the world stays.
- A piece that isn't connected to anything falls as a loose object: it
  tumbles, rotates, bounces and lands, with the weight of its material.
- If none of the pieces is connected to anything (a structure floating in
  the sky), the biggest piece stays and the smaller ones fall.

Loose objects are still made of normal cells: you can shoot them into
smaller pieces, set them on fire, and stand on them (your weight pushes
them down). Wood floats on water and
oil, stone sinks. Falling objects push water and sand out of the way. Very
small pieces fly off as chips instead. Only cut-off pieces fall: a heavy
overhang held by one thin connection still holds (there's no stress yet).

## Explosions

Grenades and TNT blow a hole into everything around them: a big one into
sand and earth, a smaller one into wood, and only a small one into stone. A
stone wall protects what's behind it. Explosions also set wood, oil and grass
on fire, fling water away, set off other TNT (one box after another),
and push loose objects and the player. They don't hurt the player.

## Sound

Shots, hits, explosions, splashes, burning fires and falling pieces can all be
heard, quieter when they're further away and from the side they're on. There
are no sound files: the game makes all its sounds itself when it starts. `M`
turns the sound off and on.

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
water levels out, and settled areas go to sleep. They also check that the maps
are at rest when loaded and that the player starts in free space.

To look at the maps without starting the game, save them as pictures (they end
up in the `target` folder):

```sh
cargo test save_map_pictures -- --ignored
```

## Project structure

| File              | Contents                                                     |
| ----------------- | ------------------------------------------------------------ |
| `src/main.rs`     | Window, main loop, switching modes, drawing                  |
| `src/menu.rs`     | The menus (main menu, map picker, pause menu) and the logo   |
| `assets/`         | The logo and icon; the game uses `logo_1x.png` and `break-apart-icon-1024.png`              |
| `src/icon.rs`     | The game's icon in the Dock                                  |
| `src/maps/mod.rs` | The maps: list, loading, shared building helpers             |
| `src/maps/cave.rs`, `src/maps/fortress.rs` | One map each                        |
| `src/maps/tests.rs` | Tests for the maps                                         |
| `src/background/mod.rs` | What's drawn behind the world: layers that scroll at different speeds |
| `src/background/sky.rs`, `src/background/cave.rs` | The sky with clouds, and the cave's rock walls |
| `src/sandbox.rs`  | Sandbox mode: material picker and painting                   |
| `src/player.rs`   | The player: running, jumping, flying, swimming, collision with the world, weight |
| `src/figure.rs`   | What the player looks like: pixel art, poses, held weapons   |
| `src/weapons.rs`  | The four weapons                                             |
| `src/explosions.rs` | Explosions: what they destroy, light and fling away        |
| `src/sound/mod.rs` | Which sounds there are, and playing them (kira)             |
| `src/sound/synth.rs` | Makes the sounds from tones and noise                     |
| `src/particles.rs` | Bullets, flames, water drops, grenades, chips and sparks flying freely |
| `src/bodies.rs`   | Loose objects: cut-off pieces that fall and tumble (rapier2d physics) |
| `src/world/mod.rs`     | The cell grid, chunk waking and moving cells around      |
| `src/world/falling.rs` | Gravity: falling and flying up (splashes)                |
| `src/world/sand.rs`    | Sand                                                     |
| `src/world/liquid.rs`  | Water and oil: flowing, waves and pressure               |
| `src/world/fire.rs`    | Fire, burning wood, and what fire does to its neighbors  |
| `src/world/gas.rs`     | Smoke and steam                                          |
| `src/world/look.rs`    | What cells look like: light, edges, glow                 |
| `src/world/tests.rs`   | Tests for the simulation                                 |
| `src/chunk.rs`    | Chunks and dirty rectangles: which areas need simulating     |
| `src/material.rs` | The materials and their colors and properties                |
| `src/objects.rs`  | The library of objects: boxes, TNT, barrels...               |
| `src/pattern.rs`  | The materials' patterns: rock, bricks, planks, earth...      |
| `src/noise.rs`    | Repeatable "randomness" for maps and patterns                |
| `src/camera.rs`   | Camera position, zoom and screen/world coordinate conversion |

## Roadmap

- [x] Step 1: pixel grid, material picker, painting, falling sand and flowing water
- [x] Step 2: chunks with dirty rectangles for a bigger world, camera
- [x] Step 3: fire, smoke/gas, material reactions
- [x] Step 4: player and camera following, shooting that destroys pixels
- [x] Step 5: rigid bodies made of pixels that break apart (rapier2d)
- [x] Step 6: main menu, map picker, and two maps (cave, wooden fortress)
- [x] Explosions (grenades, TNT) and sound
- [ ] Step 7: sandbox tools (brush size, spawn objects, pause/step, save/load)

## Credits

Inspired by Noita and Teardown. Petri Purho's GDC 2019 talk "Exploring the Tech
and Design of Noita" explains the falling-sand, chunk and rigid-body techniques.
