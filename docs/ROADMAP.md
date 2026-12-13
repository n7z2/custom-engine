# Roadmap

The goal is in [FEATURE_COMPLETE.md](FEATURE_COMPLETE.md). Each area has its own
plan with numbered steps:

| Area | Where it stands |
|---|---|
| [Sound](roadmap/SOUND.md) | step 1 done, echo zones |
| [Player and interaction](roadmap/PLAYER.md) | walking, flashlight, using things |
| [Events and story](roadmap/EVENTS.md) | zones and events |
| [Widgets and screen effects](roadmap/UI.md) | widget steps 1 to 3 done (blocks, designer, animations; screen, level, cameras); game code shows widgets and sets text; images, colours, animations from code next |
| [C++ game code](roadmap/CPP.md) | test level classes in C++; every function next |
| [Game code](roadmap/GAME_CODE.md) | actors, events, timers, tags; ray casts and E by tag next |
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

1. [x] Flashlight, lights placed in the level
2. [x] Sound 1: foundation, ambience, footsteps
3. [x] Sound 3: reverb and ambience zones
4. [x] Player 1: "press E" prompt, crosshair
5. [x] Cameras 1 and 2: a camera on a monitor, VHS overlay
6. [x] Test level in its own folder (rule 9): `test_level/` with its code and assets; engine and editor without any mention of it
7. [x] C++ 1 (rule 11): the test level's classes in C++, calling the Rust engine
8. [ ] Game code, tags and looking: tags, ray casts, the player's look, and choosing what E does by the tag of what the player looks at, each in Rust and C++ ([Game code](roadmap/GAME_CODE.md) 1 and 3); tags done
9. [ ] Widgets 1 to 4 and screen effects 5: UE-style widgets in screen space, world space and on cameras, post-process shaders; then the VHS look rebuilt in `test_level/` and `render/vhs.rs` removed
10. [ ] C++ 2: every function so far in C++ (spawn, sound settings, VHS, widgets)
11. [ ] Game code 1 to 3, the rest: prefabs from code, timers and sequences, forces, hit and enter callbacks, each in Rust and C++
12. [ ] C++ 3: the game as a DLL, hot reload
13. [ ] Player 2: pick up, inspect, inventory, keys
14. [ ] Events 1 and 2: more events, conditions
15. [x] Editor 2 and 7: select several, hide, warning before losing work
16. [x] Object settings 1 to 5, World building 1 to 5: first version
17. [ ] Enemies 1 and 2: animation, finding the way
18. [ ] Sound 4 and 5: music, stingers, monsters that hear
19. [ ] Enemies 3 and 4: senses, chase, getting caught
20. [ ] A finished game 1 to 3: menus, saving, build

Everything else in the plans comes after that, or when a game needs it.

The older, more technical list by phase (stencil shadows, additive animation, lock-on
and so on) is in git: `git show 7c7a62e:docs/ROADMAP.md`.
