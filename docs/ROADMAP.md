# Roadmap

The goal: an open-source engine for making AA games in C++ with an editor that works
like Unreal Engine 5.8 (rules 14 and 15), keeping its PS2 look (rule 6). The first
game it must make is the 10-minute one in [FEATURE_COMPLETE.md](FEATURE_COMPLETE.md).

How the work is split, as in many studios using Unreal:
- **Made in Blender and imported finished:** models, animations, shape keys, effects
  as pictures in frames or animated meshes (see [Editor](roadmap/EDITOR.md), "Left to
  Blender", and [blender_guide.md](blender_guide.md)).
- **Put together in the editor:** levels, lights, sounds, volumes, prefabs, scenes.
- **Written as game code in C++:** every mechanic (rule 13), from the engine's
  general building blocks (rule 14).

Each area has its own plan with numbered steps; a step's done items say what there
is, its open items what comes next.

| Area | What it is (in Unreal) | Where it stands |
|---|---|---|
| [Editor](roadmap/EDITOR.md) | the Unreal Editor: viewport, Outliner, Details, World Settings, Content Browser, Play In Editor, Project Settings | Outliner, Details, Content Browser, Sequencer, undo, autosave, prefabs, the viewport toolbar as Unreal's (view modes, snapping steps, orthographic views, show flags) |
| [Object settings](roadmap/OBJECTS.md) | what Details sets on an actor: physics, collision, materials, components | physics, collision on and off, material, shape, tags, one class |
| [World building](roadmap/WORLD.md) | Place Actors: shapes, sky, weather, particles, volumes, landscape | shapes, sky, clouds, weather, particles, sound zones |
| [Rendering](roadmap/RENDERING.md) | lights, the bake, the look, big levels | baked lights, flashlight, the PS2 look |
| [Game code](roadmap/GAME_CODE.md) | what C++ classes call: `AActor`, `UGameplayStatics`, traces, overlaps, input | actors, events, timers, tags, ray casts, the player's look, attaching, bounds and box overlaps, collision volumes |
| [C++ game code](roadmap/CPP.md) | a project's C++ module, Live Coding | the Apartment's classes in C++; a DLL with hot reload later |
| [Widgets and screen effects](roadmap/UI.md) | UMG built from C++, post-process materials | widgets made from code (item 16); screen effects next |
| [Player and interaction](roadmap/PLAYER.md) | the player character and what it does (game code) | walking, flashlight, E by tag, picking up |
| [Characters and enemies](roadmap/ENEMIES.md) | Character, animation states, navigation, AI senses | one that follows you unseen |
| [Sound](roadmap/SOUND.md) | Sound Waves, attenuation, Audio Volumes, mixes | placed sounds, falloff, walls, footsteps, echo and ambience zones |
| [Events and story](roadmap/EVENTS.md) | triggers and level scripting, without code | zones and events |
| [Cameras and video](roadmap/CAMERAS.md) | cameras, render targets, media on TVs | security cameras on TVs, VHS look, video |
| [Cutscenes and story scenes](roadmap/CINEMATICS.md) | Sequencer, cinematic cameras, dialogue | object and bone tracks |
| [A finished game](roadmap/SHIPPING.md) | menus, saving, packaging | nothing yet |

## Next up

In this order. Each line is one or two sessions and gets a place in the Apartment
level (or, for the editor, is checked by eye next to Unreal, rule 15). Tick it here
and in its plan.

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
8. [x] Game code, tags and looking: tags, ray casts, the player's look; then E taken out of the engine (rule 13): no more engine E → `interact`, `Actor::interact` / `prompt`, or built-in prompt and crosshair. The Apartment's E, prompt and crosshair written in C++ from `look_ray` (now `physics.cast_ray` along `camera.view_point()`), tags, events and a screen widget ([Game code](roadmap/GAME_CODE.md) 1 and 3); tags done
9. [x] Editor: select several, hide, warning before losing work ([Editor](roadmap/EDITOR.md) 3 and 13)
10. [x] Object settings 1 to 5, World building 1 to 5: first version
11. [x] Editor, the viewport toolbar as Unreal 5.8's ([Editor](roadmap/EDITOR.md) 2): view mode dropdown with radio buttons (Lit, Unlit, Wireframe, Lit Wireframe, Lighting Only, Light Complexity, Collision, Baked Lighting); snapping toggles for move, rotate and scale, each with a dropdown of steps; Perspective / Top / Front / Side views; Show flags; camera speed; Game View (G). World / Local and the gizmo buttons move into it
12. [x] Editor, Content Browser file work ([Editor](roadmap/EDITOR.md) 6): delete with Unreal's "used by" check (force delete, replace references), rename, duplicate, move by dragging into folders, levels and prefabs updated; Unreal's right-click menus
13. [x] Engine functions in our own style (rule 16, [Game code](roadmap/GAME_CODE.md) 10; all 4 parts done): game classes written like Unreal C++ (inherit from `ps2::Actor` / `Pawn` / `Character` / a controller, override `on_begin`, `on_tick`, `on_end`...) calling the engine through members grouped by system instead of a `ctx` argument. Every function game code can call (`ActorContext`, the C API, `ps2/actor.hpp`) checked against the Unreal C++ function for the same job and reshaped to match its inputs, results and object, then named in our style, e.g. `walk_to` -> `nav.move_to(place, within)` returning `MoveResult` with `on_move_done` (Unreal `MoveToLocation` / `MoveToActor`); `walk` -> `motion.add_input`; `can_see` -> a line-of-sight check (Unreal `LineOfSightTo`); `seen_by_player` -> a recently-rendered check (`WasRecentlyRendered`); walking speed -> `movement.max_walk_speed`; `after` -> `timers.after` / `timers.every` / `timers.cancel`; `look_ray` / `ray` -> `camera.view_point` + `physics.cast_ray(start, end, ignore)`; keys -> `input.just_pressed`. The Apartment's C++ classes, tests and `docs/manual` updated (old -> new table, each with its Unreal equivalent); nothing kept under the old names. Classes we lack (a controller) added only as far as these need; ask first if it grows big
14. [x] Modern resolution and screen (rule 6; plan in [Rendering](roadmap/RENDERING.md) 6): the editor viewport draws at its own size like Unreal's, with a switch to preview the game's resolution and render scale; the game at the player's resolution (720p to 4K or the monitor's own, 16:9 and other shapes), window, borderless or full screen, frame limit and vsync, defaults in Project Settings and changed from game code (Unreal: `UGameUserSettings` screen resolution, fullscreen mode, apply); the PS2's low resolution kept as a per-project render scale (Unreal: screen percentage), off by default; widgets scale with the screen (Unreal: DPI scaling); F9 and `--res` replaced by these; [Rendering](roadmap/RENDERING.md) 4 and 6 and [Editor](roadmap/EDITOR.md) updated
15. [x] Collision volumes: box, sphere and capsule volumes on any object (set in Details > Collision Volume or with `physics.set_volume` / `remove_volume`) that block nothing and tell its class when something enters and leaves (`on_overlap_begin` / `on_overlap_end`), with what's inside them asked from code (`physics.overlapping`, `overlapping_of`, `is_overlapping`); `OverlapAll` / `OverlapOnlyPawn` and a tag per volume; drawn in the editor and the Collision view mode; in Rust and C++, C API 12 (Unreal: Box, Sphere and Capsule Collision components, `NotifyActorBeginOverlap`, `GetOverlappingActors`). Then the Apartment uses them: `EventZone` and the doors' "someone's in the way" from a volume ([Game code](roadmap/GAME_CODE.md) 3)
16. [x] Widgets from code (all 5 parts done: the Apartment's widgets all made in C++, the options menu with input modes for the mouse, the old widget-file system removed in part 5, C API 17; plan in [Widgets](roadmap/UI.md), "Roadmap item 16 in parts"; replaces the widget designer and `.widget.ron` files): game code builds its interface from elements (text, box, image, button, lists, anchors and alignment) and changes them while playing, over the player's view, on a panel in the level, on a camera's picture; in Rust and C++ (Unreal: building UMG/Slate widgets in C++). The Widget Designer, widget files and their loading removed; the Apartment's crosshair and prompt, keypad, camcorder, CCTV, notice, battery and options rebuilt in C++ ([Widgets](roadmap/UI.md) 1 to 4)
17. [x] Editor, layout as Unreal 5.8's (all 5 parts done: tabs that dock, float and close, the Window menu, the default layout, kept per user; the Content Drawer; the menu bar; the main toolbar; the status bar with the unsaved count, and toasts; parts in [Editor](roadmap/EDITOR.md) 1) ([Editor](roadmap/EDITOR.md) 1 and 5): tabs that dock, float and close; the Window menu; Unreal's default layout (Outliner top right, Details below, World Settings as its own tab); the menu bar, main toolbar and status bar as Unreal's; toasts instead of status-bar lines
18. [x] Input actions, and mechanics out of the engine (rule 13; in parts, [Game code](roadmap/GAME_CODE.md) 4: all 5 parts done: 1, input actions and mapping contexts in Rust and C++, C API 18, the Apartment's E, Tab, F10, F11 and 1 to 9 on them; 2, WASD, Shift, Space and V as the Apartment's actions in its C++ `PlayerCharacter`, from new general functions `motion.control_rotation`, `movement.jump` / `stop_jumping`, `movement.set_orient_to_movement`, `camera.set_arm_length` (C API 19), the engine's `player_input`, `ViewMode` and V removed; 3, mouse look as the game's: the mouse's movement as keys of an action (`"MouseX"`, `"MouseY"`, `"MouseXY"`, Unreal's `Mouse XY 2D-Axis`), new `motion.add_yaw_input` / `add_pitch_input` (`AddControllerYawInput` / `PitchInput`) and `camera.set_view_pitch_limits` / `view_pitch_min` / `view_pitch_max` (`ViewPitchMin` / `Max`), C API 20; the Apartment's `PlayerCharacter` binds "Look", sensitivity and invert as fields; the engine's `player_look` and `mouse_sensitivity` removed; 4, the flashlight as the Apartment's C++ `Flashlight` class (on an Empty of its own, F as its action "Flashlight") from new general functions: `light.add_spot_light` (Unreal `AddComponentByClass` with a `USpotLightComponent`), `light.set_visible` / `is_visible`, `set_intensity` / `intensity`, `set_colour` / `colour`, `set_range` / `range`, `set_cone_angle` / `cone_angle` (`SetVisibility`, `SetIntensity`, `SetLightColor`, `SetAttenuationRadius`, `SetOuterConeAngle`; on placed lights too) `transform.set_attach_lag` (`USpringArmComponent::CameraLagSpeed` / `CameraRotationLagSpeed`, worked out after the view moves) and `camera.arm_object` (the root of the view's arm at the eyes, Unreal's `USpringArmComponent` itself), C API 21; the engine's `flashlight` module, its `Flashlight` component and F removed; 5, the engine's Esc / click for the mouse moved to the game's: new `input.set_mouse_captured` / `is_mouse_captured` (`FViewport::CaptureMouse` / `HasMouseCapture`), `input.keys_just_pressed` (also in `Widgets`; a focused widget's `NativeOnKeyDown`, `UInputKeySelector`) `input.binding_value` (a key mapping's modifiers) and `widgets.is_hovered` (`UWidget::IsHovered`), C API 22, and every key's name read back (Bevy's `KeyCode` names for keys without a short one); the Apartment's `PlayerCharacter` binds Esc and the left button; in the editor's Play Esc stops and the game never sees it, Shift+F1 frees the mouse, a click in the viewport takes it back (Unreal's PIE); the Apartment's options menu has CONTROLS, rebinding a key by clicking its line and pressing one (a mouse button: clicking outside the menu), Escape or a click on the menu cancelling, the key pressed not doing its action; not saved between runs until "Settings for players" (Game code 8)): the engine reads no gameplay keys itself; games define input actions and bind keys and buttons to them, changeable while playing (Unreal: Enhanced Input, Input Actions, Mapping Contexts). WASD, Shift, Space and V become the Apartment's bindings (E on panels already is: `widgets.aim_pointer` / `press_pointer` from Hands, item 16 part 3); the flashlight becomes an Apartment class built from a light attached to the view and light settings from code; input modes (`input.set_mode`, the cursor, `release_held_keys` on a mode change and when typing ends, Unreal's `SetInputMode` and `FlushPressedKeys`) are already done (item 16 part 4b-2) and the engine's own Esc / click for the mouse in `InputMode::Game` moves to the game's bindings ([Game code](roadmap/GAME_CODE.md) 4)
19. [ ] Editor, Details as Unreal 5.8's ([Editor](roadmap/EDITOR.md) 4): Transform section with locked scale and Mobility, right-click copy and paste, dragging on names, units, asset pickers with thumbnails and "use selected", object pickers with an eyedropper (no typed names), colour picker, arrays, greyed-out fields, tooltips from C++ comments, "show only modified", favourites
20. [ ] Screen effects ([Widgets](roadmap/UI.md) 5): post-process shaders; then the VHS look rebuilt in `test_level/` and `render/vhs.rs` removed
21. [ ] Editor, Project Settings and Editor Preferences windows ([Editor](roadmap/EDITOR.md) 10): the game's name, start level, input actions and their keys, collision channels, rendering, sound groups; keyboard shortcuts, camera and mouse, autosave, interface size
22. [ ] C++ 2: every function so far in C++ (spawn, sound settings, VHS, widgets)
23. [ ] Game code 1 to 3, the rest: prefabs from code, timers and sequences, forces, hit callbacks, each in Rust and C++
24. [ ] C++ 3 and 4: the game as a DLL, hot reload (Unreal's Live Coding), **Tools > New C++ Class**, the C++ Classes folder in the Content Browser, building from the toolbar
25. [ ] Editor, Play In Editor as Unreal's ([Editor](roadmap/EDITOR.md) 9): play options (selected viewport, new window, standalone, Simulate), pause and step, Eject (F8), Play From Here, keep changes made while playing
26. [ ] Attachment, visibility and item data: attach to an actor or a socket and detach, show and hide, physics on and off, data assets read from files, a 3D object drawn in a widget (Unreal: `AttachToActor` and sockets, `SetActorHiddenInGame`, `SetSimulatePhysics`, Data Assets, a scene capture in UMG; attaching, bounds and box overlaps done). Then the Apartment: inspect, inventory and keys built from them (picking up and putting down done)
27. [ ] Editor, assets from Blender ([Editor](roadmap/EDITOR.md) 7): import settings per file, Import and Reimport, reimport when a file changes, model, texture, sound and animation windows; the [Blender guide](blender_guide.md) updated (rule 10)
28. [ ] Events 1 and 2: more events, conditions
29. [ ] World, light and rules as Unreal 5's ([World building](roadmap/WORLD.md) 2, [Editor](roadmap/EDITOR.md) 5, [Game code](roadmap/GAME_CODE.md) 5): Directional Light, Sky Light and height fog as placed objects, post-process volumes; World Settings for the game mode, gravity and Kill Z
30. [ ] Object settings, components and collision presets ([Object settings](roadmap/OBJECTS.md) 2 and 6): several components on one object, added with + Add in Details; collision presets and channels as Unreal's; simple collision shapes from Blender
31. [ ] Animation and navigation: animation state machines driven from code, with blends (Unreal: Animation Blueprint states, blend spaces); a navigation mesh built per level, shown in the editor, and paths around obstacles for any character (Unreal: NavMesh, path following, `MoveToLocation`). Then the Apartment: the Stalker walks and animates with them
32. [ ] Music and noise: music that switches and fades, one-shot stingers, and noise events with a place and loudness that listeners pick up (Unreal: audio components and MetaSounds for music, `MakeNoise` for noise). Then the Apartment: the Stalker reacts to what it hears
33. [ ] AI perception: sight (view cone, distance, line of sight, how lit the target is) and hearing (item 31's noise), set per character, with events when something is sensed or lost (Unreal: AI Perception component, sight and hearing senses, `OnTargetPerceptionUpdated`). Then the Apartment: search, chase and getting caught written in the Stalker from them
34. [ ] Editor, logs and performance ([Editor](roadmap/EDITOR.md) 11): Output Log, console commands, stats over the viewport, a profiler, Message Log
35. [ ] A finished game 1 to 3: engine pause, level loading, saving values, the build (Platforms > Package Project); the Apartment's menus and what it saves written in the game

After that, roughly in this order, each when a game needs it: prefabs that update
their placed copies ([Editor](roadmap/EDITOR.md) 8); Outliner columns and attaching
by drag (3); the Place Actors panel ([World building](roadmap/WORLD.md) 8); level
streaming and sub-levels ([Rendering](roadmap/RENDERING.md) 5); cutscenes, split
screen, dialogue and action scenes ([Cutscenes](roadmap/CINEMATICS.md)); Landscape and
Foliage modes ([World building](roadmap/WORLD.md) 6); quality settings for players
([Rendering](roadmap/RENDERING.md) 6); version control in the editor; everything else
left unticked in the plans.

The older, more technical list by phase (stencil shadows, additive animation, lock-on
and so on) is in git: `git show 7c7a62e:docs/ROADMAP.md`.
