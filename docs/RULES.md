# Rules for developing the engine

Every session follows these. When a rule and a quick fix disagree, the rule wins;
if a rule is in the way, ask before breaking it.

## 1. Nothing in a level is hard-coded

What's in a level is placed in the editor and saved in its `.level.ron`, never
written into Rust code. That includes lights, sounds, props, cameras, zones and
effects.

- **Models** (a bed, a sofa) are files in `assets/`, made in Blender or similar,
  and dragged into the level.
- **Sounds, textures, videos** are files in `assets/`, chosen in Details.
- **Lights, sounds, zones, cameras, sky** are objects in the level with their
  settings in Details.
- Rust code gives the *kinds* of things and their behaviour (a `Door` class, a
  light, a sound zone); the level decides *which, where and how many*.
- A class that needs a file or another object has a field for it, chosen in
  Details (see `sound` fields in [CODING.md](CODING.md)), not a path or name in code.
- Exceptions: the engine's own fallbacks (test pattern, checker texture) and
  tests, which may build objects in code.

## 2. Engine, editor and game are separate, like Unreal

| Here | Like in Unreal | What goes in it |
|---|---|---|
| `crates/ps2_engine` | the engine's C++ | everything a game can do: rendering, physics, sound, actors, and the functions game code calls |
| `crates/editor` | the Unreal Editor | only the interface. It calls engine functions; no game rules live here |
| `test_level/` (a game's own folder) | your project's C++ classes and Content | the classes and assets of one game (`Door`, `Stalker`), written like any game would |

- The editor never does something the engine can't: a button in the editor uses an
  engine function that game code could call too.
- Game code only uses the engine's public functions (`ctx.` and the prelude). If a
  class needs something the engine lacks, the engine gets a new function for it,
  usable by every game, instead of a workaround in the game.
- Nothing for one game, level or room goes into the engine.

## 3. The test level is made like a real game

The Apartment is built the way someone using the engine would build theirs, like
Unreal's First Person template:

- Its things are real assets from its own assets folder placed in the editor (rule 1).
- What happens in it (doors, the Stalker, scares) is its own classes, using engine
  functions only (rule 2), all in its own folder (rule 9).

## 4. Every feature is tested and in the Apartment

- Each feature gets an automatic test (`cargo test`), and a place in the Apartment
  where it's used together with everything else.

## 5. Checked by eye, reported honestly

- Anything that shows on screen is checked with a picture before it's called done.
- Each session log says plainly what wasn't checked: sound, Windows, a real
  graphics card, by hand.

## 6. Keep the PS2 look

- New graphics keep the look: low resolution, light per vertex, 16-bit colour with
  dither, fog.
- Modern effects (bloom, sharp shadows, realistic materials) only as an option,
  off by default.

## 7. Only free-to-use assets, credited

- Downloaded models, textures and sounds must have a licence that allows them in a
  game that's sold.
- Each is credited in a `CREDITS.md` in its folder, with where it came from and its
  licence.

## 8. The instruction manual is kept up to date

[docs/manual](manual/README.md) is the reference for every function game code can
call, like Unreal's C++ API reference.

- A function or type game code can use isn't done until it has an entry there:
  its syntax, what it does and gives back, an example, and the closest thing in
  Unity and Unreal.
- When a function changes or goes away, its entry changes in the same commit.
- The examples are copied into `crates/ps2_engine/tests/manual.rs`, so they're checked
  to compile and work on every `cargo test`.

## 9. The test level lives in its own folder

The engine must not know the test level exists. Everything that belongs to the
Apartment is in `test_level/`, like a game project next to the engine in Unreal:

```
test_level/
  src/        the test level's classes (Door, Stalker, the camcorder…), a crate that
              only uses engine functions
  assets/     its meshes, textures, sounds, videos, levels, prefabs, shaders, widgets
```

- `crates/ps2_engine` and `crates/editor` never name a test level file, class or
  asset. Deleting `test_level/` (and its line in the root `Cargo.toml`'s `members`,
  which Cargo needs) must leave an engine and editor that still build, run and pass
  their tests.
- Any look or behaviour of one game (a VHS overlay, a door, a monster) is built in
  its folder from engine functions. The engine only has general building blocks:
  render a camera into a picture, run a screen shader, show a widget.
- If building something in `test_level/` needs a function the engine lacks, the
  engine gets that function (rule 2), not a special case for the test level.
- The engine may ship a few general assets of its own (fallback textures, a
  default font, the default HUD widget), kept apart from any game's.

## 10. The Blender guide is kept up to date

[docs/blender_guide.md](blender_guide.md) says which Blender settings make models
fit the engine: scale, export, detail, materials, textures, collision, animation.

- When the engine changes how it loads, lights, collides with or animates models
  (a new material setting, normal maps, shape keys…), the guide changes in the
  same commit.
- It says plainly which lines are how the engine works and which are only advice.

## 11. Game code can be written in C++

The engine stays Rust; games can be written in C++, like Unreal's C++ classes.
The test level's classes are C++ (`test_level/src/*.h`, `*.cpp`) to prove it.

- Every function game code can call has a C++ version **in the same commit**: a
  line in `Ps2Api` (`crates/ps2_engine/src/actor/cpp.rs` and
  `include/ps2/engine.h`), a method in `include/ps2/actor.hpp`, its C++ syntax in
  the [manual](manual/Cpp.md), and a test.
- Functions are designed simple enough to cross to C++: numbers, `Vec3`,
  `Transform`, entities, text, flat structs. No Rust generics, closures or
  borrowed data in what game code needs; where Rust uses `get::<C>()`, C++ gets a
  named function (`walk_speed_of`).
- A C++ bug must not crash the editor where it can be avoided: exceptions are
  caught at the border and logged.
- When `Ps2Api` changes, `PS2_API_VERSION` goes up in both files.

## 12. Built and tested on Windows only

The engine runs on Windows, so it's built and tested with the Windows toolchain:
`run.cmd test`, or the Windows `cargo.exe` (`%USERPROFILE%\.cargo\bin\cargo.exe`).
Starting that Windows `cargo.exe` from a WSL2 shell is fine (from WSL:
`/mnt/c/Users/<you>/.cargo/bin/cargo.exe test --workspace --lib --bins --tests`), as
the build and tests then run on Windows. What's never used is WSL2's own Linux
`cargo`: a result from Linux doesn't say the engine works where it runs. If the
Windows toolchain can't be reached, say the tests weren't run rather than running
them on Linux.
