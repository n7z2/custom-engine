# Game code

Goal: writing a game in C++ or Rust feels like Unity's `MonoBehaviour` or Unreal's
`AActor`. A class gets a short, well named function for everything a horror game
needs, so you spend your time on ideas, not on Bevy queries. Each function also
gets a line in [CODING.md](../CODING.md) with the Unity and Unreal name next to it.

Everything goes through `ActorContext` (`ctx.`) unless it says otherwise, and every
function gets its C++ version in the same commit (rule 11, [CPP.md](CPP.md)).

Every function here is general (rule 13): it isn't made for one mechanic, and a game
without that mechanic would still use it. Mechanics (picking up, inventory, what E
does, notes) are written by the game from these, never added to the engine.

## 1. Finding and changing objects
- [x] `find("Name")`, `player()`, `get` / `get_mut`, `spawn(&data)`, `destroy(e)`
- [x] Tags, like Unreal's actor tags: any number per object (`Pickup`, `Door`,
      `Readable`, `Enemy`), added in Details and saved in the level. Dotted names
      allowed (`Item.Key.Red`) and matched by their start, like Gameplay Tags.
      `ctx.has_tag(e, "Pickup")`, `ctx.tags_of(e)`, `ctx.find_tagged("Candle")`,
      `ctx.find_all_tagged("Candle")`; in C++ too (`has_tag`, `tag_count` and
      `tag_of(e, i)` to list them). *Wanted for choosing what E does by the tag of
      what the player looks at (see 3)*
- [ ] `spawn_prefab("Characters/Rat", at)`, like `Instantiate` / `SpawnActor`,
      with the prefab chosen in Details, not written in code
- [x] `set_solid(e, bool)`; `add_tag`, `remove_tag` while playing
- [ ] `destroy_after(e, seconds)`, `set_visible(e, bool)`
- [ ] Parent and child: `attach(child, to)`, `detach(child)` (Unreal `AttachToActor`)
- [ ] `class_of::<Door>(e)` to call another class's functions directly (`GetComponent<Door>()`)
## 2. Time
- [x] `dt()`, `time()`, `after(seconds, "event")`
- [ ] Timers you can stop: `let t = ctx.timer(2.0, "event")`, `ctx.cancel(t)`, repeating
- [ ] Sequences without callbacks, like coroutines or Unreal's Delay node:
      `ctx.wait(1.0).then("lights_off").wait(0.5).then("scream")`
- [ ] Slow motion and pause: `ctx.set_time_scale(0.3)`
- [ ] Tweens: `ctx.move_to(e, point, seconds, Ease::InOut)`, `rotate_to`, `fade_light`
## 3. Physics
- [x] `can_see(e)`, `seen_by_player()`
- [x] Ray casts: `ctx.ray(from, direction, max)` gives what it hits, where, its normal
      and distance (`Physics.Raycast`, `LineTraceByChannel`); objects to ignore; in C++
      as a flat `Ps2Hit` struct
- [x] The player's look: `ctx.look_ray(max)`, `ctx.view_transform()`;, the same ray from the eyes that E uses
      now, giving the object hit (its root, not a collider), where, and its tags
- [x] Using things by tag, in game code only (rule 13): the engine's own E →
      `interact`, `Actor::interact` / `prompt` and the built-in prompt and crosshair
      go. The Apartment's C++ class on the Player does it: what it looks at
      (`look_ray`) and its tags decide what E does (`Door`: sends it "use";
      `Pickup`: held in front of the view, following it, until E again puts it
      down), and a screen widget shows the prompt and crosshair. Engine functions
      this needs: `look_ray`, `view_transform()` (where the player's view is and
      faces, like `Camera.main.transform`), `set_solid(e, bool)`
- [x] `overlap_box(center, half_size, rotation, ignore)`: the solid objects in a box
      (`BoxOverlapActors`, `Physics.OverlapBox`); `bounds_of(e)` (`GetActorBounds`).
      The Apartment's Hands only puts things down where there's room; its doors wait
      for whoever is in their way
- [x] Attaching: `view()`, `attach(child, parent, offset)`, `detach(child)`
      (`AttachToActor`, `transform.SetParent`); what's held follows the view the same frame
- [ ] `overlap_sphere(at, radius)`, `overlap_capsule` (`SphereOverlapActors`)
- [ ] Collision volumes (roadmap item 9): box, sphere and capsule volumes on any
      object, set in Details or added from code, that block nothing; the class gets
      `on_overlap_begin(other)` / `on_overlap_end(other)`, and `overlapping(volume)`
      lists what's inside (Unreal's Box and Sphere Collision components,
      `OnComponentBeginOverlap`, `GetOverlappingActors`; Unity's trigger colliders).
      Which objects count, by tag or characters only, chosen per volume. Then the
      Apartment's `EventZone` and doors use them
- [ ] Forces: `add_force`, `add_impulse`, `set_velocity` on props (`AddForce`)
- [ ] Callbacks for solid things: `on_hit(other, speed)` (`OnCollisionEnter`, `OnHit`)
## 4. Input
- [x] `key_pressed(key)`, `key_just_pressed(key)`
- [ ] Actions instead of keys: `ctx.action("Use")`, `ctx.axis("Move")`, keys and
      gamepad set in one place and changeable in the options menu (Unity Input System,
      Unreal Enhanced Input); the actions and their keys edited in Project Settings
      ([EDITOR.md](EDITOR.md) 10)
- [ ] Gamepads: buttons, sticks, rumble
- [ ] Mouse: `ctx.look_delta()`, holding the cursor free for puzzles
## 5. Player and camera
- [ ] Game mode as Unreal's: a class per level (chosen in World Settings) that holds
      the rules, which class is the player and which shows the HUD
- [ ] `ctx.freeze_player(bool)`, `ctx.teleport(e, at)`
- [ ] Camera: `shake(strength, seconds)`, `look_at(e, seconds)`, `set_fov`,
      switching to a placed camera and back (`SetViewTargetWithBlend`)
- [ ] Screen: `fade_out(seconds)`, `fade_in`, `flash(colour)`
## 6. Things on screen
Messages, subtitles, notes and menus are made by the game from widgets (rule 13);
the engine only adds what widgets lack. Widgets are being rebuilt to be made from
code instead of designed in files ([Widgets](UI.md), roadmap item 10).
- [x] `show_widget`, `hide_widget`, `set_text` (also on widgets placed in the level)
- [ ] Widgets built from code: elements made, changed and taken away while playing
      ([Widgets](UI.md) 1 to 4)
- [ ] Widgets that give back what was clicked, for menus made by the game
- [ ] Game: "It's locked." text, subtitles with who speaks, notes closed with E,
      written in the Apartment
## 7. Sound, light, animation
- [x] `play_sound`, `start_sound`, `stop_sound`
- [ ] `play_sound_at(sound, point)`, music: `play_music(file, fade)`, `stop_music`
- [ ] Lights: `set_light(e, on)`, `set_intensity`, `flicker(e, seconds)`
- [ ] Animation: `play_animation(e, "Open")`, `on_animation_end`, blending
      (`Animator.Play`, `PlayAnimMontage`)
## 8. Game state and saving
- [ ] A `Game` class, one per game, that lives across levels (Unreal `GameMode` and
      `GameInstance`): score, rules, what happens when the player dies
- [ ] Story flags and numbers: `ctx.flag("saw_ghost")`, `ctx.set_flag(...)`, `ctx.count(...)`
- [ ] Saving: fields marked `#[save]` are written to the save file (`SaveGame`, `PlayerPrefs`)
- [ ] `ctx.load_level("Basement")`, keeping flags and inventory (`LoadScene`, `OpenLevel`)
- [ ] Settings for players: volume, brightness, keys, stored apart from saves
## 9. Tools for writing code
- [ ] `ctx.draw_line`, `draw_sphere`, `log` shown in the editor while playing
      (`Debug.DrawLine`, `DrawDebugSphere`)
- [ ] `on_draw_editor()`: a class draws its own lines in the editor (`OnDrawGizmos`)
- [ ] Buttons in Details from code: `#[button] fn test_scare()` (`[ContextMenu]`,
      `CallInEditor`)
- [ ] Console while playing (\` key): run events, set flags, teleport, god mode
- [ ] Faster turnaround: rebuild only the game crate and reload it, keeping the level
- [ ] A template game crate and one example game in `examples/`, using most of this
