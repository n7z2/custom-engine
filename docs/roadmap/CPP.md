# C++ game code

Goal: a whole game written in C++ (rule 11), with the engine and editor staying
Rust, like a game module in Unreal. Same functions, same names as the Rust ones
in the [manual](../manual/README.md).

## 1. Foundation
- [x] C interface: class tables (`Ps2Class`) and the engine's functions (`Ps2Api`)
- [x] `ps2/actor.hpp`: `ps2::Actor`, `ps2::Pawn`, `ps2::Character` with the engine as members grouped by system (rule 16; first a `ps2::Context`), fields shown in Details
- [x] C++ exceptions caught and logged, not crashing the editor
- [x] The test level's classes (Door, EventZone, RoomSwitch, Stalker) rewritten in C++
## 2. Every function in C++
- [ ] `spawn` (level objects and prefabs from C++), `play_sound_with` (sound settings)
- [x] ~~`set_vhs`~~ not needed: the engine's VHS look was removed (roadmap item 20
      part 6); a game makes it with a screen effect (`screen.add_effect`, in C++)
- [x] The widget functions, in C++ from the start (roadmap item 16, [UI.md](UI.md)
      "Roadmap item 16 in parts"); widget files and their functions removed (API 17)
- [ ] Each new Rust function after this gets its C++ version at once (rule 11)
- [ ] Manual pages show a C++ line under every Rust one
## 3. The game as a DLL
- [ ] The game builds as its own `.dll` / `.so` with CMake or Visual Studio; no Rust in its folder
- [ ] The editor and the game's `.exe` load it; the API version is checked
- [ ] Hot reload: rebuild while the editor runs, classes update (Unreal Live Coding)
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
