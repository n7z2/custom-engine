# C++ game code

Goal: a whole game written in C++ (rule 11), with the engine and editor staying
Rust, like a game module in Unreal. Same functions, same names as the Rust ones
in the [manual](../manual/README.md).

## 1. Foundation
- [x] C interface: class tables (`NosClass`) and the engine's functions (`NosApi`)
- [x] `nos/actor.hpp`: `nos::Actor`, `nos::Pawn`, `nos::Character` with the engine as members grouped by system (rule 16; first a `nos::Context`), fields shown in Details
- [x] C++ exceptions caught and logged, not crashing the editor
- [x] The test level's classes (Door, EventZone, RoomSwitch, Stalker) rewritten in C++
## 2. Every function in C++
Roadmap item 23 (done, session 98). What Rust game code could call that C++
couldn't (each `ActorContext` group's functions against `actor.hpp`):
`world.spawn`, `sound.play_with`; `components.get` / `get_mut` stay Rust-only
(generic; C++ gets a named function per job, as `movement.max_walk_speed_of`).
Sound groups' volumes from game code are new in both languages:
[SOUND.md](SOUND.md) 1.
- [x] `world.spawn(nos::LevelObjectData)` (an Empty with a class and its fields,
      `nos::ActorData`; nothing for an unknown class, in Rust too) and
      `sound.play_with(nos::SoundSource, nos::SoundPlace)` in C++, C API 31;
      `tests/cpp_parity.rs` guards rule 11 (each Rust group function has a C++
      method of its name; `NosApi` the same in `cpp.rs` and `engine.h`); the
      Apartment's Hands play the put-down sound where the thing lands (prefabs
      from code: roadmap item 24)
- [x] ~~`set_vhs`~~ not needed: the engine's VHS look was removed (roadmap item 20
      part 6); a game makes it with a screen effect (`screen.add_effect`, in C++)
- [x] The widget functions, in C++ from the start (roadmap item 16, [UI.md](UI.md)
      "Roadmap item 16 in parts"); widget files and their functions removed (API 17)
- [ ] Each new Rust function after this gets its C++ version at once (rule 11)
- [ ] Manual pages show a C++ line under every Rust one
## 3. The game as a DLL
- [ ] The game builds as its own `.dll` / `.so` with CMake or Visual Studio; no Rust in its folder
      (built by CMake: item 31 part 1; no Rust: part 5)
- [x] The editor and the game's `.exe` load it; the API version is checked (item 31 part 1)
- [x] Hot reload: rebuild while the editor runs, classes update (Unreal Live Coding; item 31 part 2)
## 4. Comfort
- [ ] Field tooltips in Details from the C++ comments
- [ ] Editor: **Tools > New C++ Class** makes the `.h` and `.cpp` from a parent class,
      "Open in Visual Studio / VS Code", as in Unreal
- [ ] A "C++ Classes" folder in the Content Browser: the game's classes, dragged into
      the level like assets
- [ ] Build the game's C++ from the editor's toolbar, errors in the Output Log
- [ ] Debugging guide: breakpoints in C++ with Visual Studio attached to the editor
- [ ] Your own data shared between classes (a game's health or inventory, written
      in the game, rule 13)

## Roadmap item 31 in parts (planned 2026-12-18)
Sections 3 and 4 above. Each part builds, passes the tests, and leaves the Apartment
as it was, in the editor and its game exe. One part added, last: the engine's own
editor and game exes opening a project, which takes the last Rust out of the game's
folder; it needs the user's word first (below), so it doesn't hold up the others.
- [x] Part 1, the game's C++ as a library of its own (`.dll`), built with CMake, loaded
  by the editor and the game's exe with its API version checked. Decided:
  - **CMake**, as every project's build (the user's to confirm, item 31's questions):
    Visual Studio opens a CMake folder as it is (Open Folder), so does VS Code, and it
    makes a `.so` on Linux later. Visual Studio 2026 Community brings CMake 4.3 and
    Ninja with it, not on the PATH: the engine's build tool (`nos_build_tool`) finds
    them there with `vswhere`, else on the PATH, else in `CMAKE`. Unreal has its own
    build tool and makes Visual Studio solutions; a CMake folder is the nearest common
    thing
  - The engine gives the CMake part (`crates/nos_engine/cmake/NosGame.cmake`,
    `nos_add_game(Name src)`): every `.cpp` in the folder, C++17, the engine's
    headers, the `///` comments read by the header tool, now also an exe
    (`nos_header_tool`, built with the engine), into `Binaries/Name.dll` beside the
    game's `CMakeLists.txt`, the same for every configuration (Unreal:
    `Binaries/Win64`). The game's own `CMakeLists.txt` is four lines
  - The library hands over its classes as before (`NOS_GAME_CLASSES` makes the
    exports): `nos_game_classes`, and new `nos_game_api_version` (checked before
    anything else is called), `nos_game_build` (debug or not) and `nos_game_error`
  - The engine loads a copy of the library (from the system's temp folder), never the
    file in `Binaries/`, so building again while the editor runs isn't stopped by
    Windows. Loaded once a process and never unloaded (part 2 changes that). The DLLs
    it needs are looked for in `Binaries/` beside the original (a game ships its own
    there), the exe's folder and System32, not the PATH. Copies left by earlier runs
    are cleared, but not those made in the last 10 seconds
  - `NOS_API_VERSION` is the only thing that tells a library from an engine it
    wasn't built for, so it now goes up when anything the two share changes:
    `NosApi`, `NosClass`, and every struct and enum number in `engine.h` (it said
    `NosApi` only). `tests/cpp_parity.rs` pins `engine.h`, comments left out, to the
    version: changing it fails there until the version goes up. Kept at 44
  - Clear words, never a crash, for: no file (build it first), not a library this
    computer can load, one it needs missing (a debug build needs Visual Studio's debug
    runtime), failed as it started, not a game's library, built for another API
    version or before versions were checked, and a C++ exception while making the
    classes (its text). A class whose constructor throws is left out. In the log, and
    as a toast in the editor (`crates/editor/src/toast.rs`)
  - Not avoidable: a global object whose constructor throws. Windows says the
    library failed as it started (said in words), but Visual C++'s runtime is left
    half started and the program crashes as it closes (tried with a small program).
    The words say so; the manual will say not to throw in globals
  - A debug build runs in a release editor (nothing but numbers and text cross, and
    neither side frees the other's memory), with a note that it's slower and needs the
    debug runtime: Unreal refuses another configuration's modules, but there it's
    needed, here it isn't
  - Tested with real libraries: `test_level/tests/game_library.rs` loads the
    Apartment's and four built from `tests/dll/GameProbe.cpp` (as it is, debug, an
    older API, a class that throws); the engine's own tests (`actor/cpp_game.rs`) give
    it fake exports, a missing file, a text file and a library of Windows'
  - The Apartment builds this way: `test_level/CMakeLists.txt`. Its `build.rs` runs the
    same CMake build on every `cargo build` (RelWithDebInfo, Release for `--release`),
    so `cargo run -p test_level --bin apartment-editor` and the tests work as before;
    its test classes (`tests/cpp`) are still compiled into the tests. Its two Rust
    launchers stay for now (part 5)
- [x] Part 2, Hot Reload while the editor runs (Unreal: Live Coding, Ctrl+Alt+F11):
  a new copy of the library loaded when the file changes, every placed object of its
  classes made again with its fields kept, the old one unloaded once nothing of it is
  left; a failed build keeps the old one. Decided (`actor/hot_reload.rs`):
  - **The editor watches, the game's exe doesn't.** `CppHotReload::watch` (off by
    default, the editor turns it on) looks at each library's file 4 times a second;
    by hand: Build > C++ > Hot Reload, Ctrl+Alt+F11 (`CppHotReload::reload_now`),
    which reloads even an unchanged file. Each outcome is a `CppHotReloadReport`, a
    toast in the editor ("Reloaded the game's C++", "Hot Reload waits for Play to
    stop", "Hot Reload failed: the game's C++ is as it was"). Unreal watched a
    module's DLL the same way (its old Hot Reload); Live Coding builds as well,
    which is part 3 here
  - **A file is used once it's whole:** not written for 1 s (`CPP_GAME_SETTLE`)
    and not open for writing by anything (a linker): a half-written DLL is never
    loaded. A library that fails to load or fails its checks (a broken build,
    another API version, a class that throws making the classes) leaves the old one
    as it was, with why; it's tried again when the file changes again, or by hand
  - **While editing,** a placed object is only its data (its C++ object is made when
    play starts), so a reload swaps the classes in the registry: each object keeps
    its fields by name, one the class no longer has or of another kind is dropped
    (`ActorClass::fit`, Unreal's copy by name after a reload), a new one has its
    default; a class gone leaves its objects' data alone ("no such class" at Play,
    as for a Rust class taken out). The undo history gets the same (the editor's
    `history::follow_hot_reload`, not a step): undo, redo and what's unsaved stay
    as they were. The level's file keeps a dropped field until it's saved
  - **While playing, it waits until Play stops** (said once), then reloads. Why: the
    objects of play hold state in memory laid out by the old classes, with their
    timers, widgets, routines and the `std::function`s they keep, which a changed
    class can't take over; ending them early would end the play session. Unreal's
    Live Coding patches functions in place during play, which keeps that memory
    but can't change a class's fields either. To change it: `reload_cpp_game` in
    `hot_reload.rs` is where play is checked; stopping play first there would
    reload at once
  - **The old library is unloaded once nothing of it is left:** each class in the
    registry and each object of one keeps it (an `Arc`); when the last goes,
    Windows unloads it (its globals' destructors run), its `Binaries/` folder is
    taken out of the DLL search (`RemoveDllDirectory` with the cookie
    `AddDllDirectory` gave) and its copy deleted. While editing that's at once;
    after Play, when Stop has removed play's objects. The engine never keeps a
    pointer into a library apart from these (the C++ side's callbacks all go
    through its class table)
  - **DLLs a game ships in `Binaries/` (FMOD, Steam) aren't copied:** Windows loads
    them from there and keeps them locked while the game's library is loaded.
    They're other people's and don't change while the editor runs; one a game
    builds itself can't be written over while its library is loaded (said in
    `cpp_game.rs`, and the manual will say it). Copying them too would break those
    that look for their own files beside them
  - Tested with real libraries (`test_level/tests/game_library.rs`): `GameProbe`
    and `GameProbeB` (Probe with a field gone, one added and another `on_begin`,
    and a class more): fields kept and dropped, the new way at Play, the old copy
    gone (Windows can't delete a loaded DLL); a broken file and one for API 1 keep
    B; back to A, the class and field B added gone; a file open for writing isn't
    loaded; changed while playing it waits and reloads as Play stops; by hand when
    unchanged
- [ ] Part 3, building from the editor: a Build button in the top bar and Tools >
  Build C++ (`nos_build_tool`), then Hot Reload; the compiler's errors and warnings in
  a list the editor shows (Unreal: Output Log, Message Log), "the game's code is
  missing or built for another version: build it now?" at start
- [ ] Part 4, Tools > New C++ Class (a parent class, a name, the `.h` and `.cpp` made,
  listed in the game's classes file, Open in Visual Studio / VS Code) and a C++
  Classes folder in Assets, its classes dragged into the level
- [ ] Part 5, the engine's own editor and game exes open a project (`--project
  folder`, its `project.ron`, `assets/` and `Binaries/`), so a game's folder has no
  Rust: the Apartment's `Cargo.toml`, `build.rs`, `lib.rs` and launchers go, its Rust
  tests (the engine's test functions are Rust) stay as a test package of their own.
  Needs the user's word: `run.cmd`, scripts and the agents' instructions name `-p
  test_level --bin apartment-editor`
- Later (section 4): field tooltips are done (the header tool); the debugging guide
  and data shared between classes stay in section 4
