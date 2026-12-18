# Coding a game in this engine

A game's code lives in its own folder next to the engine, like an Unreal project:
the test level's is **`test_level/`** (`src/` for code, `assets/` for files). Its
classes are built into a library in `Binaries/`, and the engine's own `editor` and
`nos_game` exes open the folder with `--project test_level` (`run.cmd` does it all),
so a class you write shows up in the editor once it's built (Build C++).

## Coming from Unreal

| Unreal | Here |
|---|---|
| `AActor` | a class deriving from `nos::Actor` (Rust: a struct with `impl Actor`) |
| `APawn` | `nos::Pawn` (Rust `Pawn`): something that can be told to move (`movement`, `jump`, `yaw`, `pitch`; running is `movement.set_max_walk_speed`) |
| `ACharacter` | `nos::Character` (Rust `Character`): a pawn with a capsule that walks, jumps, climbs steps and pushes props |
| `APlayerController` + camera, spring arm | `PlayerController`: marks the player's pawn, holds the camera on its arm (`camera.set_arm_length`) and its pitch limits (`camera.set_view_pitch_limits`); its keys and mouse look are the game's input actions (the Apartment's `PlayerCharacter`: `"MouseXY"` to `motion.add_yaw_input` / `add_pitch_input`) |
| `UActorComponent` | a Bevy `Component` |
| `class AStalker : public ACharacter` | `class Stalker : public nos::Character` (Rust: `#[require(Character)]`) |
| `UPROPERTY(EditAnywhere)` | `f.add("name", &T::member)` in `fields` (Rust: any field of the struct, with `#[derive(ClassFields)]`) |
| UnrealHeaderTool reading the comment above a `UPROPERTY` as its tooltip | the engine's header tool (`nos_header_tool`, run by the game's CMake build) reading the `///` comment above a C++ field; `#[derive(ClassFields)]` in Rust |
| `BeginPlay`, `Tick(DeltaSeconds)`, `EndPlay` | `on_begin()`, `on_tick(dt)`, `on_end()` |
| `GetActorLocation()`, `ActorHasTag()`, `GetWorld()->...` | the class's members, grouped by system: `transform.location()`, `tags.has(e, "Door")`, `world.find("Door")` (Rust: `ctx.transform().location()`) |
| Interact interface, "press E" widget | the game's own: a class (on an object of its own next to the Player) using `camera.view_point()`, `physics.cast_ray`, tags and `events.send(e, "use")`, and a screen widget (the Apartment's `Hands`) |
| A flashlight: `USpotLightComponent` on the camera, `SetVisibility`, `SetIntensity` | the game's own: a class on an object of its own that gives it a spot light (`light.add_spot_light`), attaches it to `camera.arm_object()` (the eyes, as Unreal's spring arm itself) with `transform.attach` and `transform.set_attach_lag` (Unreal's spring arm rotation lag), and switches it with an input action (`light.set_visible`) (the Apartment's `Flashlight`) |
| `LineTraceSingleByChannel`, `FHitResult` | `physics.cast_ray(start, end, ignore)`, `Hit` |
| `SetTimer`, `ClearTimer`, `FTimerHandle`; custom events | `timers.after(seconds, fn)`, `timers.every`, `timers.cancel(handle)`, `TimerHandle`; `events.send(...)`, `on_event` |
| `SpawnActor`, `Destroy` | `world.spawn(...)` (Rust only for now), `world.despawn(...)` |
| `AddMovementInput`, `GetControlRotation`, `Jump`, `MaxWalkSpeed`, `bOrientRotationToMovement`, AI `MoveToLocation` / `MoveToActor`, `OnMoveCompleted` | `motion.add_input(...)`, `motion.control_rotation()`, `movement.jump()`, `movement.set_max_walk_speed(...)`, `movement.set_orient_to_movement(...)`, `nav.move_to(...)` / `nav.move_to_object(...)`, `on_move_done(how)` |
| Trigger Volume, Box Collision | an object with a Collision Volume (Details) and a class with `on_overlap_begin` / `on_overlap_end`, such as the Apartment's `EventZone` |
| Level blueprint | `EventZone`s that send events to objects by name or tag |

Rust has no class inheritance. A class is *built on* others instead: a `Stalker`
requires `Character`, which requires `Pawn`. You get everything they do, and can
read or change them with `ctx.components().get` and `get_mut`. C++ classes inherit
as in Unreal.

## Your first actor

Classes are written in **C++** (rule 11), like Unreal's C++ classes; the engine
is Rust underneath. (Rust classes still work: `app.add_actor::<T>()` in the
game's plugin, with the Rust syntax in the manual.)

1. Make `test_level/src/Spinner.h`:

   ```cpp
   #pragma once
   #include <nos/actor.hpp>

   /// Turns around. The event "use" switches it on and off: the Apartment's
   /// Hands class sends it when the player presses E on an object tagged Usable.
   class Spinner : public nos::Actor {
   public:
       /// How fast it turns. Its tooltip in Details.
       float speed = 90.0f;

       // What Details shows: the field and its unit (Unreal's UPROPERTY meta);
       // the comment above it is its tooltip, read by the engine's header tool.
       static void fields(nos::Fields<Spinner>& f) {
           f.add("speed", &Spinner::speed).units(nos::Unit::DegreesPerSecond);
       }

       void on_tick(float dt) override {
           if (stopped) return;
           nos::Transform t = transform.get();
           t.rotation = nos::Quat::from_rotation_y(nos::radians(speed) * dt) * t.rotation;
           transform.set(t);
       }

       void on_event(const std::string& name, nos::Entity) override {
           if (name == "use") stopped = !stopped;
       }

   private:
       bool stopped = false;   // not in `fields`: not shown or saved
   };
   ```

   Longer classes put the functions in a `Spinner.cpp`, as `Door.cpp` does.
2. Register it in `test_level/src/Game.cpp`: `#include "Spinner.h"` and add
   `NOS_CLASS(Spinner)` to the list.
3. Rebuild and start the editor (`.\run`). Select an object, choose **Spinner**
   under **Details > Actor class**, set its fields, give it the tag `Usable` under
   **Tags**, and press Play.

C++ itself: [manual/Cpp.md](manual/Cpp.md).

The object only exists between Play and Stop. The level file stores the class
name and the fields you changed, so a new default in code reaches every object
that didn't override it. Stop puts everything back: moved, destroyed and spawned
objects.

## What an actor can do

Its members, grouped by system (rule 16); in Rust the same groups hang off `ctx`
(`ctx.transform().location()`). The [instruction manual](manual/README.md) has
each function with its syntax, an example and its Unreal equivalent:

| | |
|---|---|
| `self` (Rust `ctx.me()`) | this actor's object |
| `world.delta_seconds()`, `world.time_seconds()` | seconds since the last frame / since Play started |
| `input.is_down(key)`, `input.just_pressed(key)` | keyboard |
| `transform.get()`, `transform.set(t)`, `transform.location()` | this object |
| `transform.get_of(e)`, `location_of(e)`, `distance_to(e)`, `bounds_of(e)` | another object |
| `transform.attach(child, parent, offset)`, `transform.detach(child)` | one object following another |
| `world.player_pawn()`, `world.find("Name")` | get another object, by its Outliner name |
| a field `nos::Entity door;` with `f.add("door", &Keypad::door, "Door")` (Rust `door: ObjectRef<Door>`, `self.door.get()`) | another object chosen in Details with an object picker, not a name in code (Unreal `TObjectPtr<ADoor>`; manual: [Objects](manual/Actor.md#objects)) |
| `tags.has(e, "Door")`, `tags.all(e)`, `tags.add`, `tags.remove` | its tags, set in Details (Unity `CompareTag`, Unreal `ActorHasTag`) |
| `world.first_with_tag("Candle")`, `world.all_with_tag("Candle")` | objects by tag (`FindGameObjectsWithTag`, `GetAllActorsWithTag`) |
| `components.get::<C>(e)`, `components.get_mut::<C>(e)` | another object's components, or your own (Rust) |
| `physics.cast_ray(start, end, ignore)` | the first solid thing on a line: what the player looks at (from `camera.view_point()`) (Unreal `LineTraceSingleByChannel`) |
| `physics.overlap_box(...)`, `physics.set_collision_enabled(e, on)` | what's in a box; collision on and off |
| `physics.set_volume(e, volume)`, `physics.overlapping()`, `on_overlap_begin(other)` / `on_overlap_end(other)` | collision volumes: what comes in and goes out (Unity `OnTriggerEnter`, Unreal `NotifyActorBeginOverlap`, `GetOverlappingActors`) |
| `camera.view_point()`, `camera.object()` | the player's view |
| `sound.play(some_sound)` | play a sound here, once |
| `sound.start(e)`, `sound.fade_out(e, seconds)` | a sound placed in the level |
| `widgets.create_on_screen()`, `widgets.add(parent, type, name)`, `widgets.set_text(e, text)`, `widgets.on_clicked(button, fn)` | an interface over the view, made from code |
| `widgets.create_on_panel(panel)`, `widgets.create_on_camera(camera)` | the same on a Panel in the level, or over a placed camera's picture |
| `widgets.aim_pointer(start, end, ignore)`, `widgets.press_pointer()`, `widgets.release_pointer()` | press a panel's buttons: the game aims and presses (Unreal `UWidgetInteractionComponent`) |
| `widgets.on_check_changed(box, fn)`, `on_value_changed`, `on_text_changed`, `on_text_committed`; `is_checked`, `value`, `text` | check boxes, sliders and text boxes: told when the player changes them, read any time |
| `widgets.play_blink(e, every, shown)`, `play_fade`, `play_move`, `set_opacity`, `set_translation` | blinking, fading and moving over time, without building the widget again (Unreal widget animations) |
| `events.send(e, "event")` | call `on_event` of another actor, next frame |
| `world.spawn(&data)` (Rust), `world.despawn(e)` | add or remove objects while playing |
| `log.info(text)`, `log.warning(text)` | the log, with the actor's name |
| `motion.add_input(direction, scale)` | a pawn: move that way this frame (Unreal `AddMovementInput`) |
| `nav.move_to(place, within)`, `nav.move_to_object(e, within)`, `nav.stop()` | a character: go there by itself; `on_move_done` says how it ended (Unreal `MoveToLocation`, `MoveToActor`) |
| `movement.max_walk_speed()`, `movement.set_max_walk_speed(s)`, `max_walk_speed_of(e)`, `set_max_walk_speed_of(e, s)` | a character's walking speed, its own or another's (Unreal `MaxWalkSpeed`) |
| `sight.has_line_to(e)`, `sight.has_line_from(place, e)` | a pawn: nothing solid between its eyes (or `place`) and `e` (Unreal `LineOfSightTo`) |
| `rendering.was_drawn(within)`, `rendering.was_drawn_of(e, within)` | a 3D camera drew it in the last `within` seconds (Unreal `WasRecentlyRendered`) |
| `timers.after(seconds, fn)`, `timers.every(seconds, fn)`, `timers.cancel(handle)` | call one of the class's functions later, or again and again (Unreal `SetTimer`, `ClearTimer`) |
| `ctx.ecs` (Rust) | the whole Bevy world, when the rest isn't enough |

Set `static constexpr bool ticks = false;` (Rust `const TICKS: bool = false;`) in
a class that only reacts to events.

## Events: scares without code

`EventZone` sends an event when the player walks in. With it and the classes'
events you build a scare in the editor. The storage room in the Apartment level:

| Object | Class | Fields |
|---|---|---|
| Storage Door | `Door` | |
| Zone: slam storage door | `EventZone` | target `Storage Door`, event `close`, delay 0.6 |
| Stalker | `Stalker` | asleep |
| Zone: wake stalker | `EventZone` | target `Stalker`, event `wake`, delay 3 |

| Class | Events |
|---|---|
| `Door` | `open`, `close`, `lock`, `unlock` |
| `Stalker` | `wake`, `sleep` |
| any placed Sound | `play`, `stop` |

Give your own classes an `on_event` and they work with zones too.

Instead of one object by name, a zone can tell every object with a tag: its `tag`
field `Door` closes all doors tagged `Door` (tags are set in Details).

## Actor, component or system?

- **Actor**: things there are a few of, with their own behaviour. Doors,
  monsters, puzzles, a TV.
- **Component**: data several classes share, such as `Health`. Add it with
  `#[require(Health)]`, reach it with `ctx.components().get_mut::<Health>(e)`.
- **System** (a normal Bevy system in your plugin): the same simple thing for
  hundreds of objects, such as dust, rain or insects. Actors run one at a time;
  a system goes through all of them in one fast loop.

## Props from Blender

1. Model at real size (1 unit = 1 metre), origin on the floor, front facing -Y.
2. **Light is worked out per vertex**, so cut long edges: about one vertex every
   20 cm. A wall of two triangles can't show a shadow.
3. Material: Principled BSDF with an Image Texture in Base Color. Use about 5
   pixels per cm (512x512 for a metre of wall), and 10 for things the player
   holds or reads. Tiling textures work. An **Emission** colour with strength above 0
   makes it glow, for neon and screens.
4. Export glTF 2.0 (`.glb`) into a folder in `assets/`, for example
   `assets/Meshes/Kitchen/Kitchen Props/`. Textures are packed into it.
5. Editor: drag it from the Content Browser into the level.
   - Furniture: keep its **Mobility** (Details > Transform) **Static** for baked light and shadows.
   - Something to push over: turn on **Physics**.
   - Something that does things: pick an **Actor class** and set Mobility to Movable.

`test_level/tools/make_furniture.py` builds and exports all the furniture in the
Apartment level, and shows the settings.

## Folders

By kind, then by room: `Meshes/Kitchen/Kitchen Furniture`, `Textures/Kitchen`,
`Sounds/Doors`. `Lights`, `Characters`, `Events` and `Sounds/Ready to Place` have
prefabs: objects with all their settings. Any other layout works.

- Add files in Windows Explorer; they show up when you come back to the editor.
- Make a prefab: right-click an object or folder in the Outliner > **Save as asset**.
- Move (drag onto a folder), rename (F2), duplicate (Ctrl+D) and delete (Delete)
  in the Content Browser, not in Explorer: levels and prefabs refer to
  assets by path and only the editor corrects them. Deleting shows what uses it
  first (Unreal's Delete Assets window): **Replace References** puts another asset
  in its place, **Force Delete** leaves them without it. Paths written in Rust or
  C++ code (a class's defaults) are listed there but have to be changed by hand.
- `levels` and `sequences` have to stay where they are.
- A `.gltf` and the files next to it only move together, as a folder. A `.glb`
  moves alone.

## Sound

Put files (.wav, .ogg, .mp3, .flac) in a folder in `assets/Sounds` and go
back to the editor. Double-click one in the Content Browser to hear it. Mono files work best for sounds
with a place. Note where you got them in `assets/Sounds/CREDITS.md`.

**Anywhere you choose a sound you can choose a folder**: then a random file from it
plays each time, never the same twice in a row.

- **Ambience** (rain, fridge, TV static): drag a file into the level, or
  **Add > Sound**. In Details:
  - *Shape*: full volume inside it. A sphere for things, a box for a window or room.
  - *Falloff*: metres from its edge to silence. Select it to see both in the viewport.
  - *Through walls*: what gets through walls and closed doors. They also take the
    high tones away. Only while playing.
  - *Everywhere*: no place at all, for music and wind.
  - *Pause*: random silence between repeats, for creaks and thunder.
- **On an event**: turn off *Starts with the game*, and let an `EventZone` send it
  `play`.
- **Footsteps**: select a floor, **Physics > Footsteps**. Works for rugs on it too.
- **Doors**: the sound fields of the `Door` class.
- **Volumes** per group are in the **Sound** menu. Not saved with the level.

In your own class, add a text field and say in the class's `fields` that it names
a sound (Unreal: a `TSoftObjectPtr<USoundBase>`). Details then shows a sound
picker, so no file name ends up in code:

```rust
/// Played on a click: a sound file or folder (its tooltip, with ClassFields).
click_sound: String,

// in impl Actor:
fn fields(f: &mut Fields) {
    f.field("click_sound").asset(AssetKind::Sound);
}
```

In C++: `f.add("click_sound", &Switch::click_sound).asset(nos::AssetKind::Sound);`.

```rust
ctx.sound().play(&self.click_sound);            // once, here (C++: sound.play(click_sound))

// With your own settings, following the player:
let voice = ctx.sound().play_with(
    SoundSource { volume: 0.5, looping: true, ..SoundSource::once(&*self.click_sound) },
    SoundPlace::On(player),
);
if let Some(voice) = voice {
    ctx.sound().fade_out(voice, 2.0);           // fade out in 2 seconds
}
```

## Lighting a room

- All light comes from lights you place: **Add > Point Light**, **Tube Light** or
  **Spot Light**. Their shapes are visible in the viewport: click one to select
  it, **G** hides them. Press **Bake Lighting** after changing a baked one.
- **Tube**: light bars and neon. Give it the length of the lamp and put it just
  in front. It runs along the X axis.
- **Spot**: shines along its -Z axis (a new one points down). For ceiling lamps,
  or moonlight from outside a window.
- **Fill**: a weak point light with *Shadows* off, for the darkest a room gets.
- Baked light bounces once, so a red wall colours the floor next to it.
- *World Settings* still has Ambient and Sun, which light everything at once.
  They are 0 in the Apartment; new levels start with some so they aren't black.
- **Baked** lights are free at runtime and cast shadows. Use many.
- **Dynamic** lights can flicker or move, but there can only be 8, and they
  shine through walls. Keep their range short.
- A glowing object doesn't light the room. Put a Baked light next to it.
- Doors, characters and physics props pick up baked light too: one colour and
  direction for the whole object, measured at its middle.
- The engine has no flashlight: a game makes one from a spot light added to
  an object (`light.add_spot_light`), attached to the root of the player's view
  arm at the eyes (`camera.arm_object`, `transform.attach`, `transform.set_attach_lag`
  for a beam that turns after the view) and switched with an input action (`light.set_visible`). The
  Apartment's is its `Flashlight` class (`test_level/src/Flashlight.cpp`). Any
  light's settings can be changed from code the same way (`light.set_intensity`,
  `set_colour`, `set_range`, `set_cone_angle`), until Play stops:

  ```rust
  let me = ctx.me();
  ctx.light().add_spot_light(me);
  if let Some(arm) = ctx.camera().arm_object() {
      ctx.transform().attach(me, arm, Transform::from_xyz(0.2, -0.25, 0.0));
      ctx.transform().set_attach_lag(me, 0.0, 14.0);
  }
  ```

## Testing without opening the editor

`nos_engine::testing` plays a level without a window. `test_level/tests/`
shows how: it opens doors, walks into zones and checks where the stalker went.
Run everything with `.\run test`.
