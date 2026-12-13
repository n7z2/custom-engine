# Roadmap

The goal is in [FEATURE_COMPLETE.md](FEATURE_COMPLETE.md). Each area has its own
plan with numbered steps:

| Area | Where it stands |
|---|---|
| [Sound](roadmap/SOUND.md) | step 1 done, echo zones |
| [Player and interaction](roadmap/PLAYER.md) | walking, flashlight, using things |
| [Events and story](roadmap/EVENTS.md) | zones and events |
| [Widgets and screen effects](roadmap/UI.md) | the designer and widget files are being replaced by widgets built from code |
| [C++ game code](roadmap/CPP.md) | test level classes in C++; every function next |
| [Game code](roadmap/GAME_CODE.md) | actors, events, timers, tags, ray casts, the player's look, attaching, bounds and box overlaps; collision volumes next |
| [Characters and enemies](roadmap/ENEMIES.md) | one that follows you unseen |
| [Cameras and video](roadmap/CAMERAS.md) | security cameras on TVs, VHS look |
| [Cutscenes and story scenes](roadmap/CINEMATICS.md) | nothing yet |
| [Rendering](roadmap/RENDERING.md) | light and PS2 look |
| [Editor](roadmap/EDITOR.md) | select several, hide, undo, autosave; prefabs started |
| [Object settings](roadmap/OBJECTS.md) | physics, collision, material, shape |
| [World building](roadmap/WORLD.md) | shapes, sky, clouds, weather, particles |
| [A finished game](roadmap/SHIPPING.md) | nothing yet |

## Next up

In this order. Each line is one or two sessions and gets a place in the Apartment
level. Tick it here and in its plan.

A line that names a mechanic (pick up, inventory, keys, chase) is done in two parts
(rule 13): the general engine functions it needs, in Rust and C++, then the mechanic
itself written in `test_level/` from them. The mechanic never goes in the engine.

1. [x] Flashlight, lights placed in the level
2. [x] Sound 1: foundation, ambience, footsteps
3. [x] Sound 3: reverb and ambience zones
4. [x] Player 1: "press E" prompt, crosshair
5. [x] Cameras 1 and 2: a camera on a monitor, VHS overlay
6. [x] Test level in its own folder (rule 9): `test_level/` with its code and assets; engine and editor without any mention of it
7. [x] C++ 1 (rule 11): the test level's classes in C++, calling the Rust engine
8. [x] Game code, tags and looking: tags, ray casts, the player's look; then E taken out of the engine (rule 13): no more engine E → `interact`, `Actor::interact` / `prompt`, or built-in prompt and crosshair. The Apartment's E, prompt and crosshair written in C++ from `look_ray`, tags, events and a screen widget ([Game code](roadmap/GAME_CODE.md) 1 and 3); tags done
9. [ ] Collision volumes: box, sphere and capsule volumes on any object (set in Details or added from code) that block nothing and tell its class when something enters and leaves (`on_overlap_begin` / `on_overlap_end`), with what's inside them asked from code; in Rust and C++ (Unreal: Box and Sphere Collision components, `OnComponentBeginOverlap`, `GetOverlappingActors`). Then the Apartment uses them: `EventZone` and the doors' "someone's in the way" from a volume ([Game code](roadmap/GAME_CODE.md) 3)
10. [ ] Widgets from code (replaces the widget designer and `.widget.ron` files): game code builds its interface from elements (text, box, image, button, lists, anchors and alignment) and changes them while playing, over the player's view, on a panel in the level, on a camera's picture; in Rust and C++ (Unreal: building UMG/Slate widgets in C++). The Widget Designer, widget files and their loading removed; the Apartment's crosshair and prompt, keypad, camcorder, CCTV, notice, battery and options rebuilt in C++ ([Widgets](roadmap/UI.md) 1 to 4)
11. [ ] Mechanics out of the engine (rule 13): the flashlight becomes an Apartment class, from general functions (a light attached to the view, `set_light`); the gameplay keys the engine reads itself (WASD, Shift, Space, V, F, E on placed widgets) come from input actions the game sets ([Game code](roadmap/GAME_CODE.md) 4)
12. [ ] Screen effects ([Widgets](roadmap/UI.md) 5): post-process shaders; then the VHS look rebuilt in `test_level/` and `render/vhs.rs` removed
13. [ ] C++ 2: every function so far in C++ (spawn, sound settings, VHS, widgets)
14. [ ] Game code 1 to 3, the rest: prefabs from code, timers and sequences, forces, hit callbacks, each in Rust and C++
15. [ ] C++ 3: the game as a DLL, hot reload
16. [ ] Player 2: the engine functions for holding and showing things (item data files, a 3D object in a widget; `attach`, `bounds_of`, `overlap_box` done); then inspect, inventory and keys written in the Apartment from them (picking up and putting down done)
17. [ ] Events 1 and 2: more events, conditions
18. [x] Editor 2 and 7: select several, hide, warning before losing work
19. [x] Object settings 1 to 5, World building 1 to 5: first version
20. [ ] Enemies 1 and 2: animation, finding the way (engine: animation from code, navigation mesh, `walk_to` around obstacles)
21. [ ] Sound 4 and 5: music, stingers, noise (engine: music, `make_noise` and hearing; the monster that listens is the Apartment's)
22. [ ] Enemies 3 and 4: senses in the engine (view cone, light at a point); search, chase and getting caught written in the Apartment's Stalker
23. [ ] A finished game 1 to 3: engine pause, level loading, saving values, the build; the Apartment's menus and what it saves written in the game

Everything else in the plans comes after that, or when a game needs it.

The older, more technical list by phase (stencil shadows, additive animation, lock-on
and so on) is in git: `git show 7c7a62e:docs/ROADMAP.md`.
