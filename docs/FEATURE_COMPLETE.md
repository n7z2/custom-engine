# What "feature complete" means

The goal: make short first-person horror games like *Alternate Watch*, *Relive
the Fear*, *The Gretlow Tapes* and *DEADCAM*, with a PS2 look, without changing
the engine itself. You model in Blender, place things in the editor, and write
behaviour in your game's own crate (like `test_level/`).

**The test: a 10-minute game that a friend can download, start from a menu, play
to an ending, quit, and continue.** When that works, the engine is feature
complete. Everything after it is polish.

The list says what a game made with the engine can do. The mechanics in it
(flashlight, inventory, keys, notes, hiding, menus) are written as game code in the
game's own folder from general engine functions (rule 13), and the Apartment shows
each one; none of them is built into the engine.

## The list

**Make a place**
- [x] Editor: place, move, undo, save levels
- [x] Blender models with textures, tiling and glow
- [x] Baked light and shadows, flickering lights, fog, PS2 output
- [x] Collision, physics props
- [x] Baked light on characters, doors and props
- [x] Duplicate and multi-select in the editor
- [ ] More than 8 dynamic lights, chosen per object

**Be someone in it**
- [x] First and third person, walk, run, jump, use things with E
- [x] Footsteps that depend on the floor
- [ ] Crouch, head bob, stamina
- [x] Flashlight
- [ ] Flashlight batteries
- [x] "Press E" prompt, crosshair (the Apartment's `Hands` class)
- [ ] Pick up, inspect, carry and throw objects
- [ ] Inventory, keys for locked doors
- [ ] Notes and diary
- [ ] Hiding places

**Have things happen**
- [x] Classes in code with fields in the editor
- [x] Timers, events between objects, zones
- [x] Doors that lock and slam
- [x] Sound: 3D, ambience, muffled by walls, started by events
- [ ] Reverb, music
- [ ] More event types: lights off, show an object, jumpscare
- [ ] Conditions: only with the key, only after another event
- [ ] Switching levels

**Be hunted**
- [x] An enemy that walks, and knows if you see it
- [ ] Finding a way around walls (navigation mesh)
- [ ] Patrol, hear, search, chase, lose you
- [ ] Animated characters: Mixamo clips with idle/walk/run blending
- [ ] Getting caught: death scene, back to checkpoint

**Through a lens**
- [ ] Camera view on a monitor: the base of *Alternate Watch*
- [ ] Camcorder and CCTV overlay: scanlines, noise, REC, date, battery
- [ ] Night vision, zoom
- [ ] Anomalies: objects that change when nobody's looking, and reporting them

**Be a game**
- [ ] Text on screen: subtitles, choices, dialogue
- [ ] Main menu, pause, settings
- [ ] Save and continue
- [ ] Cutscenes with the sequencer: camera cuts and events
- [ ] Standalone build in a folder you can share

**Only some of the games need**
- [ ] Driving (*Relive the Fear*)
- [ ] Microphone input (*Relive the Fear*)
- [ ] Lua scripts that reload while playing

## What each game needs most

| Game | Most important pieces |
|---|---|
| *Alternate Watch* | camera monitors, anomalies, CCTV overlay, menus |
| *The Gretlow Tapes* | camcorder overlay, flashlight, sound, notes |
| *DEADCAM* | camcorder overlay, chasing enemy, animation, events |
| *Relive the Fear* | dialogue, cutscenes, driving, microphone |

## The test level

`assets/levels/Apartment.level.ron` grows with the engine: every new feature
gets a place in it. Living room and kitchen (neon, a flickering tube, moonlight, rain, TV static),
bedroom (neon and a warm lamp), and a nearly dark storage room with a scare.
