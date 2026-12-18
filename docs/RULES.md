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
| `crates/nos_engine` | the engine's C++ | everything a game can do: rendering, physics, sound, actors, and the functions game code calls |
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

The engine is for AA games with a PS2 core look (the user's choice, 2026-12-12).

- The look comes from the art and how it's lit, not from a small screen: light
  per vertex, low-poly models, small textures with sharp (nearest) filtering,
  16-bit colour with dither, fog. New graphics keep those.
- The screen is modern: HD resolutions (720p to 4K, or the monitor's own), 16:9 and
  other shapes, window, borderless or full screen, chosen by the player. A low
  internal resolution (the PS2's chunky pixels) is a per-project option, a render
  scale like Unreal's screen percentage, not forced.
- Modern effects (bloom, sharp shadows, realistic materials) only as an option,
  off by default.
- PBR-style textures (normal and roughness maps on the same per-vertex light) are
  wanted as such an option, to compare a more modern surface with the plain PS2
  one: the look is still being decided, so both must stay easy to switch.
- **Lighting Method** (decided 2026-12-16), a Project Settings choice like
  Unreal's lighting methods, overridable per level: **Per-vertex lighting** (the
  PS2 way, the default) or **Per-pixel lighting** (real-time lights and shadows,
  volumetric fog, bloom, ambient occlusion, as Unreal 4's dynamic lighting). The
  same level and the same placed lights work in both; every lighting feature from
  then on works in both. Called by these technical names, never an engine's brand
  name (rule 15). Textures keep their sharp filtering in both.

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
- The examples are copied into `crates/nos_engine/tests/manual.rs`, so they're checked
  to compile and work on every `cargo test`.

- **For now the manual waits (decided 2026-12-15).** While the engine is being
  built, new and changed functions don't get manual pages. Each gets one line in
  [DOCS_TODO.md](DOCS_TODO.md) instead (the function, its file, the Unreal
  equivalent), and the pages are written together in the last roadmap item. The
  `///` comment on each function in the code is still written (it's short, and
  tooltips and the manual come from it). `tests/manual.rs` is only changed when
  the code it uses changes, so it keeps compiling.

## 9. The test level lives in its own folder

The engine must not know the test level exists. Everything that belongs to the
Apartment is in `test_level/`, like a game project next to the engine in Unreal:

```
test_level/
  project.ron its settings; `--project test_level` opens it in the engine's own
              editor and game exes
  src/        the test level's classes (Door, Stalker, the camcorder…), C++ that
              only uses engine functions
  assets/     its meshes, textures, sounds, videos, levels, prefabs, shaders
  tests/      its automatic tests, a crate of their own (the only Rust there)
```

- `crates/nos_engine` and `crates/editor` never name a test level file, class or
  asset. Deleting `test_level/` (and its tests' line in the root `Cargo.toml`'s `members`,
  which Cargo needs) must leave an engine and editor that still build, run and pass
  their tests.
- Any look or behaviour of one game (a VHS overlay, a door, a monster) is built in
  its folder from engine functions. The engine only has general building blocks:
  render a camera into a picture, run a screen shader, show a widget.
- If building something in `test_level/` needs a function the engine lacks, the
  engine gets that function (rule 2), not a special case for the test level.
- The engine may ship a few general assets of its own (fallback textures, a
  default font), kept apart from any game's. A new project's view is blank: no HUD
  until the game's own code builds one.

## 10. The Blender guide is kept up to date

[docs/blender_guide.md](blender_guide.md) says which Blender settings make models
fit the engine: scale, export, detail, materials, textures, collision, animation.

- When the engine changes how it loads, lights, collides with or animates models
  (a new material setting, normal maps, shape keys…), the guide changes in the
  same commit.
- It says plainly which lines are how the engine works and which are only advice.
- **For now it waits too (decided 2026-12-15):** a change to how models are used
  gets one line in [DOCS_TODO.md](DOCS_TODO.md), and the guide, the README and
  `docs/CODING.md` are brought up to date in the last roadmap item.

## 11. Game code can be written in C++

The engine stays Rust; games can be written in C++, like Unreal's C++ classes.
The test level's classes are C++ (`test_level/src/*.h`, `*.cpp`) to prove it.

- Every function game code can call has a C++ version **in the same commit**: a
  line in `NosApi` (`crates/nos_engine/src/actor/cpp.rs` and
  `include/nos/engine.h`), a method in `include/nos/actor.hpp`, its C++ syntax in
  the [manual](manual/Cpp.md), and a test.
- Functions are designed simple enough to cross to C++: numbers, `Vec3`,
  `Transform`, entities, text, flat structs. No Rust generics, closures or
  borrowed data in what game code needs; where Rust uses `get::<C>()`, C++ gets a
  named function (`movement.max_walk_speed_of`).
- A C++ bug must not crash the editor where it can be avoided: exceptions are
  caught at the border and logged.
- When `NosApi` changes, `NOS_API_VERSION` goes up in both files.

## 12. Built and tested on Windows only

The engine runs on Windows, so it's built and tested with the Windows toolchain:
`run.cmd test`, or the Windows `cargo.exe` (`%USERPROFILE%\.cargo\bin\cargo.exe`).
Starting that Windows `cargo.exe` from a WSL2 shell is fine (from WSL:
`/mnt/c/Users/<you>/.cargo/bin/cargo.exe test --workspace --lib --bins --tests`), as
the build and tests then run on Windows. What's never used is WSL2's own Linux
`cargo`: a result from Linux doesn't say the engine works where it runs. If the
Windows toolchain can't be reached, say the tests weren't run rather than running
them on Linux.

## 13. The engine gives building blocks; games make the mechanics

Game mechanics are game code in the game's own folder (the Apartment's in
`test_level/src`, in C++), never built into the engine. That covers picking up,
inspecting, inventory, keys and locks, doors, notes, a flashlight, stamina, health,
hiding, what E does and what the screen says about it, how a monster hunts, menus.
The engine gives general functions that these, and many other mechanics nobody has
thought of yet, are built from, like Unreal gives line traces, attachments, tags and
widgets but no inventory.

- **The test for an engine function:** would a game without this mechanic still use
  it? `physics.cast_ray`, `transform.attach`, `tags.add`, `widgets.create_on_screen`, `set_light`, `save_value` pass;
  `pick_up`, `add_to_inventory`, `unlock_door`, `drain_stamina` don't, and are
  written in the game instead.
- **Named for what they do, not what they were made for:** `transform.attach(child, to)`, not
  `hold_item`; `make_noise(at, range)`, not `alert_monsters`.
- **A roadmap item that names a mechanic** ("Player 2: pick up, inventory, keys")
  means two parts: the general engine functions it needs (each in Rust and C++, in
  the manual, tested, rule 8 and 11), then the mechanic itself built in `test_level/`
  from them, as one example of what they can make. The mechanic's code never moves
  into the engine afterwards.
- **No mechanic runs by itself:** the engine doesn't read gameplay keys or decide
  what happens in a game on its own. Character movement (walk, run, jump, steps,
  collide) is a building block, like Unreal's Character Movement; which key does what
  is the game's.
- **Engine plugins stay general:** a plugin per module (rule 2) is for things like
  physics, sound, widgets, characters, never for one mechanic.
- What was built into the engine before this rule and isn't general is listed in the
  roadmap ("Mechanics out of the engine") and moved to `test_level/`.

| Mechanic (game code) | Built from (engine) |
|---|---|
| Use with E, the prompt | `camera.view_point` and `physics.cast_ray`, tags, `events.send`, `input.just_pressed`, a screen widget with `widgets.set_text` |
| Pick up, inspect | `transform.attach` to the view, `physics.set_collision_enabled`, `set_visible`, physics on and off |
| Inventory, keys | the game's own data, tags, widgets, saved values |
| Flashlight | a light attached to the view, `set_light`, a key |
| Notes, subtitles | `widgets.create_on_screen`, `widgets.set_text`, `set_image` |
| A monster that hears and hunts | `make_noise` and hearing, `sight.has_line_to`, `nav.move_to` with paths, `timers` |
| Menus, pause | widgets, time scale, `load_level`, `quit` |

## 14. Look at how big engines do it before adding an engine function

When a mechanic needs something the engine doesn't have, first look at how
established engines give it (Unreal first, then Unity and Godot) and add the general
building block they offer, not something shaped like the mechanic. A door that
mustn't swing through people needs Unreal's `BoxOverlapActors`, not a "door
blocked" check; a carried thing needs `AttachToActor`, not `hold_item`; a keypad
showing digits needs `SetText` on a widget, not a keypad feature.

- Ask: which Unreal function or component would a developer reach for? Give ours the
  same job and inputs, named for what it does (rule 13), with nothing in it about the
  mechanic that asked for it.
- Keep it as general as theirs: options a second game would need (what to ignore,
  a rotation, a filter) go in from the start when they're cheap.
- Its manual entry names the Unreal and Unity equivalents (rule 8), so people coming
  from them find it.
- If no big engine has such a function, that's a sign it belongs in game code.

## 15. The editor: familiar to Unreal users, its own look and names

Someone who knows Unreal Engine 5.8 should find their way at once, but the editor
is not a copy of it: it has **its own panel names, its own layout and its own
look** (decided 2026-12-15, to keep clear of Epic's look and names). Copy how
Unreal *works*, not how it *looks*. Rule 14 is about what the engine *does*; this
rule is about how the editor *looks and feels*.

- **Same way of working.** Panels that dock as tabs, a viewport with its own
  toolbar, a tree of the level's objects, a properties panel, an asset browser, a
  status bar. Options chosen the way Unreal users expect: a dropdown with radio
  buttons where one is chosen (Lit / Unlit / Wireframe, Perspective / Top /
  Front), check boxes where several can be on (show flags), a toggle with a
  dropdown of values next to it (snapping).
- **Same shortcuts** (they're common to editors, and users' hands know them):
  W / E / R, F to focus, G for game view, End to the floor, Ctrl+D, F2,
  Ctrl+Space, Alt+drag to duplicate, Ctrl+1..9 camera bookmarks, F8 while playing.
- **Our own names.** Never Unreal's panel, menu or feature names; use these, and
  for anything new pick a plain name for what it does:

  | Unreal | Ours |
  |---|---|
  | Outliner | **Scene** |
  | Details | **Properties** |
  | World Settings | **Level Settings** |
  | Content Browser / Content Drawer | **Assets** / **Asset Tray** |
  | Place Actors / Quick Add | **Create** (+ Create) |
  | Selection Mode | **Select** |
  | Sequencer | **Timeline** |
  | Output Log / Message Log | **Console** / **Messages** |
  | Editor Preferences | **Preferences** |
  | Eject (F8) | **Detach** |
  | Actor (menu, and "actor" in the UI) | **Object** (code keeps `Actor` classes) |
  | Viewport 1 | **Viewport** |
  | Default Editor Layout | **Default Layout** |
  | Live Coding | **Hot Reload** |
  | Platforms > Package Project | **Export > Export Game** |

  Plain words any editor uses stay (File, Edit, Window, Help, Play, Simulate,
  Project Settings, Lit, Static / Movable).
- **Our own layout.** One top bar: the menus on the left, Play / Simulate / Stop
  in the middle, Save, Create, Select and Export on the right (Unreal has a menu
  row and a toolbar row). **Scene** on the left, full height beside the viewport;
  **Properties** on the right, with **Level Settings** as a tab beside it; the
  **Asset Tray** along the bottom (Ctrl+Space). The status bar keeps its job.
- **Our own look.** A dark charcoal theme with a muted amber accent (not Unreal's
  grey-blue and blue highlight), our own spacing and rounded panels, icons from the
  open icon font we use. Never Unreal's icons, logos, images, fonts or text.
- **Core first, extras later.** Build what a level designer uses all the time
  (the panel, its main controls, names, shortcuts, the way of choosing options).
  Leave out the extras until a game needs them: eyedroppers, drag handles to
  reorder, hex and HSV boxes, saved colours, right-click copy / paste on every
  row, favourites, "show only modified", and the like. Each one left out gets one
  line under "Later" in [EDITOR.md](roadmap/EDITOR.md). A roadmap part that is
  only extras is skipped with that line.
- **Before building or changing a part of the editor,** look at how Unreal 5.8 does
  it (what a user expects it to do) and write the plan in a few lines, then give
  it our names and look. If unsure what 5.8 does, say so; don't invent.
- **Units stay metres and degrees** (1 unit = 1 m, Unreal uses centimetres); snap
  steps and fields show units (`0.5 m`, `15°`).
- **The viewport draws at its own size,** sharp, like Unreal's; how the game will
  look at its resolution and render scale is a preview you switch on, not the
  default.
- **Where we deliberately differ,** say so in [EDITOR.md](roadmap/EDITOR.md):
  anything Unreal does with tools we leave to Blender (modelling, animation, effects authoring: see EDITOR.md, "Left to Blender").
- Each part checked by eye (rule 5): works the way an Unreal user expects, looks like ours.

## 16. Engine functions: Unreal's structure, our own names

Game code is written like Unreal C++ (classes that inherit from the engine's and
override its events, functions grouped by what they belong to), with names that are
this engine's own (style "B": grouped by system). Unreal is the reference for *what*
a function does and *how* it's shaped, never for what it's called.

- **Inheritance like Unreal C++:** a game class inherits from an engine class
  (`nos::Actor`, `nos::Pawn`, `nos::Character`, a controller...) and overrides its
  events: `on_begin()`, `on_tick(dt)`, `on_end()`, `on_overlap_start(other)`. It
  calls the engine through its own members, not through a `ctx` argument:
  `nav.move_to(place, 0.5f)` inside a character, like Unreal's
  `MoveToLocation(...)` inside an AI controller.
- **Rust is the one exception:** a Rust class keeps one `ctx` argument in its events
  and reaches the same groups through it (`ctx.tags().has(door, "Open")`), because a
  Rust object can't safely hold the world while the world is being changed. C++ is
  the language games are written in, and follows this rule fully.
- **Grouped by system:** every function sits under the system it belongs to, a
  member named for it: `nav.move_to`, `motion.add_input`, `physics.cast_ray`,
  `transform.location()`, `world.despawn(self)`, `tags.has("Enemy")`,
  `timers.after(2.0f, fn)`, `hearing.emit(at, loudness)`, `components.get<T>()`,
  `input.just_pressed("E")`. Typing `nav.` shows everything navigation can do.
- **Casing:** functions, members and groups in snake_case, in C++ and Rust alike;
  types and enum values in PascalCase (`nos::Vec3`, `MoveResult::AtGoal`). Events
  start with `on_` and say what happened.
- **Unreal decides the job and shape, not the name:** before adding or renaming a
  function, look up the Unreal C++ function for that job in its public C++ API
  reference (dev.epicgames.com, "Unreal Engine API"; the C++ function, not the
  Blueprint node). Copy its inputs (an acceptance radius, an actor or a place, what
  to ignore), its results (`MoveResult::Done / AtGoal / Failed` for Unreal's
  `EPathFollowingRequestResult`), how it reports finishing (an `on_` event, like its
  delegates) and which kind of object it belongs to. Then name it in our style.
- **Never Unreal's own names:** no `BeginPlay`, `MoveToLocation`, `AActor`,
  `UCLASS`, no `A` / `U` / `F` prefixes. Words any engine uses (actor, pawn,
  character, controller, component) are fine. Unreal's source code is never copied.
- **The manual names the Unreal equivalent** of every function (rule 8), e.g.
  `nav.move_to` = Unreal `AAIController::MoveToLocation`, so people coming from
  Unreal find it. Where Unreal has none, name it generically for what it does
  (rule 13) and say so.
- **On the matching object:** a function goes in the group and on the class that
  matches where Unreal puts the job (actor, pawn, character, its movement, a
  controller, a component, the world, timers). If we lack that class, add a matching
  one rather than hanging the function somewhere else; if that's a big change, ask.
- **This rule decides every name, not just the examples here.** Names written in
  other rules, the roadmap, its plans or the manual (`walk_to`, `make_noise`,
  `attach`, `on_overlap_begin`, `set_light`...) describe the job, not the final name:
  whoever builds it uses this rule's style and updates the roadmap's wording when
  ticking the item. The same goes for anything nobody has thought of yet.
- Functions added before this rule are renamed and reshaped (roadmap: "Engine
  functions in our own style"), not kept under old names.
