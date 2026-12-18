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
- [x] The game builds as its own `.dll` / `.so` with CMake or Visual Studio; no Rust in its folder
      (built by CMake: item 31 part 1; no Rust but its tests: part 5)
- [x] The editor and the game's `.exe` load it; the API version is checked (item 31 part 1)
- [x] Hot reload: rebuild while the editor runs, classes update (Unreal Live Coding; item 31 part 2)
## 4. Comfort
- [ ] Field tooltips in Details from the C++ comments
- [x] Editor: **Tools > New C++ Class** makes the `.h` and `.cpp` from a parent class,
      "Open in Visual Studio / VS Code", as in Unreal (item 31 part 4)
- [x] A "C++ Classes" folder in the Content Browser: the game's classes, dragged into
      the level like assets (item 31 part 4)
- [x] Build the game's C++ from the editor's toolbar, errors in Messages (item 31 part 3)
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
    by hand: Build > C++ > Hot Reload (Ctrl+Alt+F11 until part 3 gave it to
    Build C++) (`CppHotReload::reload_now`),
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
- [x] Part 3, building from the editor (Unreal: the Compile button, Live Coding's
  compile and its progress toast, the Message Log). Decided (`crates/editor/src/
  build_cpp.rs`, `nos_build_tool`'s `job.rs` and `messages.rs`):
  - **Build > C++ > Build C++, not Tools:** our Build menu already has a C++
    section (Hot Reload), and building is what that menu does; Unreal's Tools menu
    holds New C++ Class and Open Visual Studio, which part 4 puts there. Under it
    **Cancel Build** and Hot Reload; the top bar's **Build** button beside Save (a
    hammer, a spinner while it builds), as Unreal 4 had Compile on its toolbar.
    **Ctrl+Alt+F11 is now Build C++** (Unreal's Live Coding keys build, then
    reload); Hot Reload alone has no keys (the watcher does it as a library is
    built). To undo: `shortcuts.rs`, `defaults()`, one line
  - **In the background:** `nos_build_tool::BuildJob` runs CMake's two steps in a
    thread, line by line; the editor goes on, a pending toast says seconds, the
    line it's on and "Build > Cancel Build stops it" (our toasts take no clicks,
    so no Cancel button in them). Cancel stops only what the build started: on
    Windows each step joins a job object, closed with `TerminateJobObject`, so
    the compiler and linker CMake started go with it. A second Build while one
    runs starts nothing ("Already building"); closing the editor stops a build
  - **Hot Reload takes over:** the watcher is held while building (a library half
    linked is never looked at), then let go; a library that changed is loaded by
    it once whole. Nothing changed: "Nothing changed: the C++ loaded is up to
    date". A failed build keeps the old code (a failed link deletes the file:
    then nothing is loaded until it's built), with a failure toast, and opens
    Messages
  - **Messages** (Unreal's Message Log, our name; a panel of the Window menu,
    under the viewport with Assets and the Timeline): the last build's errors,
    warnings and notes in order, each once, its place a link; a click opens the
    file at the line in Visual Studio (`devenv /Edit file /Command "Edit.GoTo
    n"`), else VS Code (`--goto file:line:column`), else the system's program;
    never in a test or a run nobody is at. **Output** shows every line; every
    line also goes into the log (target `nos_build`): there's no Console panel
    yet (EDITOR.md 11). Read: Visual C++'s `file(line,column): error C2065:`
    with its indented notes, the linker's `Keypad.obj : error LNK2019:`,
    MSBuild's (its ` [x.vcxproj]` left out), CMake's `CMake Error at file:line`
    with the lines under it, the header tool's, GCC's and Clang's; tested on
    output taken from real builds of a broken copy of the Apartment
  - **Where it builds:** CMake's build folder `build/` beside the game's
    CMakeLists.txt (the one its comment names, gitignored for the Apartment),
    RelWithDebInfo as `build.rs` builds it; the header tool is the engine's
    (`NosGame.cmake` finds it). Unreal: `Intermediate/Build`
  - **As the editor starts,** a library missing or built for another version
    (`CppGameFailure::Missing`, `OtherVersion`: what building mends; a broken
    one isn't asked about) is asked about: "Build the game's C++?", Build / Not
    now. Never in a run nobody is at, which never builds by itself either
  - Part 2's review, fixed: a class whose constructor throws in a reload is said
    to be left out (`Reloaded { left_out }`, a failure toast), not "gone"; a file
    dated ahead (another clock) counts as written; a reload asked while the file
    is written says so once (`WaitsForFile`) and is looked at 4 times a second,
    not every frame, as is one waiting for Play to stop; the file is opened
    sharing read and delete (a linker renaming over it); `CppGameLibraries`
    follows each reload; a C++ field in a level whose kind changed is skipped at
    Play with a warning, the object still made
  - Tested: the parser on real output (MSVC 14.51 through MSBuild 18.8, CMake
    4.3.1, the header tool), the job with a fake build tool (steps, failure,
    a missing program, cancel stopping a program it started at once), the
    editor's builds (works and changes a library, fails with errors, fails with
    nothing listed, a second while one runs, cancel), the question's states, the
    code editor's command lines; the fixes with real libraries
    (`GameProbeBThrows`)
- [x] Part 4, Tools > New C++ Class (a parent class, a name, the `.h` and `.cpp` made,
  listed in the game's classes file, Open in Visual Studio / VS Code) and a C++
  Classes folder in Assets, its classes dragged into the level. Done
  (`nos_build_tool`'s `new_class.rs`, the editor's `cpp_classes.rs`): the window
  takes `nos::Actor`, `Pawn` or `Character` (named as in C++) and a name checked as
  typed; Create Class writes `.h` / `.cpp` into the folder `nos_add_game` names, lists
  the class in the `NOS_GAME_CLASSES` file, opens both in the code editor and runs
  Build C++, so Hot Reload brings it in; Tools > Open C++ Project; Assets > C++
  Classes (below the assets) places a class as an Empty with it, a double-click opens
  its header. Only the engine's classes as parents for now (a game class's fields
  wouldn't carry over: EDITOR.md "Later"). Part 3's review fixed (the job ends its
  programs when closed, the code editor looked for off the UI's thread, `has_cpp`
  cached). Tested end to end: `test_level/tests/new_class.rs`
- [x] Part 5, the engine's own editor and game exes open a project (`--project
  folder`, its `project.ron`, `assets/` and `Binaries/`), so a game's folder has no
  Rust (the user's word: yes, with `run.cmd` and the scripts). Decided:
  - **`editor --project my_game`**, the folder or its `project.ron` (Unreal:
    `UnrealEditor.exe Game.uproject`), opened before the app is made
    (`project::open_project`): settings, assets, C++ and `.editor/` are that
    folder's, whatever folder it's started from. Without it, no game, as before
  - **`nos_game --project my_game`** (a crate of its own, so a game has nothing of
    the editor's) runs the game without the editor (Unreal: `-game`). Without
    `--project` it opens the project it's beside: a finished game is this exe,
    renamed, with its `project.ron`, `assets/` and `Binaries/`
  - A folder that isn't there, has no `project.ron`, or one that can't be read (with
    the place in it) is said, and nothing opens: opened anyway, the defaults would be
    saved over it
  - **Which library:** the one the project's `CMakeLists.txt` names (asked about if it
    isn't built); without one, every library in `Binaries/` that exports
    `nos_game_classes`, so FMOD's or Steam's beside it isn't taken for one
  - **The C++ is built by the engine's tool,** `nos_build_tool my_game` (Unreal:
    `Build.bat`), the same build in the same folder as Build C++
    (`GameBuild::of_project`), with the header tool beside its own exe. `run.cmd` and
    `run.sh` run it before the editor or the game (1.5 s when nothing changed)
  - The Apartment's tests are the package `apartment_tests` in `test_level/tests/`,
    the only Rust left there; its `build.rs` builds the Apartment's C++ for the tests
- Later (section 4): field tooltips are done (the header tool); the debugging guide
  and data shared between classes stay in section 4
