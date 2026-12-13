# C++

Game code in C++, with the engine staying Rust (rule 11). The functions have the
same names as the Rust ones on the other pages; this page shows how they're written
in C++. Include one header:

```cpp
#include <ps2/actor.hpp>   // crates/ps2_engine/include/ps2/actor.hpp
```

The test level's classes are all C++: `test_level/src/Door.h`, `Door.cpp` and so on.
They're the best examples.

## A class

```cpp
// Lamp.h
#pragma once
#include <ps2/actor.hpp>

/// Flickers when the player is near.
class Lamp : public ps2::Actor {
public:
    /// Metres. Shown in Details, saved with the level.
    float range = 4.0f;
    std::string buzz_sound;

    static void fields(ps2::Fields<Lamp>& f) {
        f.add("range", &Lamp::range);
        f.add("buzz_sound", &Lamp::buzz_sound);
    }

    void tick(ps2::Context& ctx) override;

private:
    bool buzzing = false;   // not in `fields`: only while playing
};
```

```cpp
// Lamp.cpp
#include "Lamp.h"

void Lamp::tick(ps2::Context& ctx) {
    bool near = ctx.distance_to(ctx.player()) < range;
    if (near && !buzzing) ctx.play_sound(buzz_sound);
    buzzing = near;
}
```

Then add it to the list in `Game.cpp` and rebuild:

```cpp
PS2_GAME_CLASSES(PS2_CLASS(Door), PS2_CLASS(Lamp))
```

It shows up in the editor under **Details > Actor class**, with its fields.

**Unity:** a `MonoBehaviour` · **Unreal:** a `UCLASS` deriving from `AActor`

## ps2::Actor

Override what the class needs; all are optional.

| C++ | Rust | Unreal |
|---|---|---|
| `void begin_play(ps2::Context& ctx)` | `begin_play` | `BeginPlay` |
| `void tick(ps2::Context& ctx)` | `tick` | `Tick` |
| `void on_event(ps2::Context& ctx, const std::string& event, ps2::Entity from)` | `on_event` | custom events, and a placed widget's buttons (`"Clicked Key1"`, see [Widget](Widget.md#pressing-its-buttons-with-e)) |
| `void end_play(ps2::Context& ctx)` | `end_play` | `EndPlay` |
| `static constexpr bool ticks = false;` | `const TICKS: bool = false;` | `bCanEverTick = false` |

`ps2::Character` is an actor that walks, collides and climbs steps, like
`ACharacter`: `class Stalker : public ps2::Character`. In Rust that's
`#[require(Character)]`.

### Fields

`static void fields(ps2::Fields<T>& f)` lists what Details shows and the level
saves: `f.add("name", &T::member)`. A field is a `float`, `int`, `bool` or
`std::string`. A text field with `sound` in its name gets a sound picker. Use the
same name as the member, in `snake_case`, so levels made with Rust classes still fit.

**Unreal:** `UPROPERTY(EditAnywhere)`

## ps2::Context

Given to every callback, as `ctx`. Only valid during that callback: don't keep it.

| C++ | What it does |
|---|---|
| `ctx.entity()` | this actor |
| `ctx.dt()`, `ctx.time()` | seconds since the last frame / since the start |
| `ctx.key_pressed("E")`, `ctx.key_just_pressed("1")` | keys by the name on them: `"A"`–`"Z"`, `"0"`–`"9"`, `"Space"`, `"Enter"`, `"Escape"`, `"Tab"`, `"Backspace"`, `"Shift"`, `"Ctrl"`, `"Alt"`, `"Up"`, `"Down"`, `"Left"`, `"Right"`, `"F1"`–`"F12"` |
| `ctx.send(e, "event")` | `on_event` of another actor, next frame |
| `ctx.after(seconds, "event")` | your own `on_event`, later |
| `ctx.play_sound(sound)` | a sound file or folder, once, here; gives the voice |
| `ctx.start_sound(e)`, `ctx.stop_sound(e, seconds)` | a sound placed in the level |
| `ctx.transform()`, `ctx.set_transform(t)`, `ctx.position()` | this object |
| `ctx.transform_of(e)`, `ctx.set_transform_of(e, t)` | another object (Rust: `get::<Transform>` / `get_mut`) |
| `ctx.position_of(e)`, `ctx.distance_to(e)` | where another object is |
| `ctx.find("Name")`, `ctx.player()` | another object, by its Outliner name |
| `ctx.has_tag(e, "Item.Key")` | it has the tag, or one under it (`Item.Key.Red`) |
| `ctx.tag_count(e)`, `ctx.tag_of(e, i)`, `ctx.tags_of(e)` | its tags, one at a time or as a `std::vector<std::string>` |
| `ctx.find_tagged("Candle")`, `ctx.find_all_tagged("Candle")` | the first object with the tag, or all of them (`std::vector<ps2::Entity>`), in the Outliner's order |
| `ctx.add_tag(e, "Open")`, `ctx.remove_tag(e, "Open")` | changes its tags until play stops |
| `ctx.ray(from, direction, max)`, `ctx.ray(from, direction, max, {a, b})` | the first solid thing along a ray, leaving out this actor (and `a`, `b`): `std::optional<ps2::Hit>` |
| `ctx.look_ray(max)` | what the player looks at, from their eyes: `std::optional<ps2::Hit>` |
| `ctx.view_transform()` | where the player's view is and the way it faces (`.forward()`) |
| `ctx.set_solid(e, false)` | walked through and missed by rays, until play stops |
| `ctx.set_draw_mode(ps2::DrawMode::Wireframe)`, `ctx.draw_mode()` | how surfaces are drawn, until play stops |
| `ctx.set_show_flag(ps2::ShowFlag::Fog, false)`, `ctx.show_flag(flag)` | fog, sky or particles drawn or not, until play stops |
| `ctx.bounds_of(e)` | the box its meshes fill: `std::optional<ps2::Bounds>` |
| `ctx.overlap_box(center, half_size)`, `ctx.overlap_box(center, half_size, rotation, {a, b})` | the solid objects in a box, nearest first, leaving out this actor (and `a`, `b`): `std::vector<ps2::Entity>` |
| `ctx.view()` | the player's camera, to attach things to |
| `ctx.attach(child, parent, offset)` | moves and turns `child` with `parent`, `offset` from it, until `detach` or play stops |
| `ctx.detach(child)` | lets go of it where it is |
| `ctx.destroy(e)` | removes an object until play stops |
| `ctx.walk(direction)`, `ctx.walk_to(point, stop_at)` | move, for a `ps2::Character` |
| `ctx.can_see(e)`, `ctx.seen_by_player()` | line of sight |
| `ctx.walk_speed_of(e)`, `ctx.set_walk_speed_of(e, speed)` | a character's speed (Rust: `get_mut::<Character>`) |
| `ctx.show_widget(path)`, `ctx.hide_widget(w)` | a widget file over the player's view, until hidden or Stop; gives its handle. A second argument, `ps2::WidgetSpace::Screen`, is the default |
| `ctx.set_text(w, "Clock", text)` | text in a shown widget's parts with that name |
| `ctx.log(text)`, `ctx.warn(text)`, `ctx.error(text)` | a message in the log, with the actor's name |

The [ActorContext](ActorContext.md) page explains each one in full; the C++
version does the same.

**Not in C++ yet** ([roadmap/CPP.md](../roadmap/CPP.md) step 2): `spawn`,
`play_sound_with`, `set_vhs`, the other widget functions, and `get` / `get_mut` for other components.

## Types

| C++ | What it is |
|---|---|
| `ps2::Entity` | any object. False if there is none: `if (ps2::Entity door = ctx.find("Door")) { … }` |
| `ps2::Hit` | what a ray hit: `object`, `point`, `normal`, `distance`; its tags with `has_tag(hit.object, …)` |
| `ps2::DrawMode` | how surfaces are drawn: `Lit`, `Unlit`, `Wireframe`, `LitWireframe`, `LightingOnly`, `LightComplexity`, `Collision`, `VertexColors`, `BakedLighting` |
| `ps2::ShowFlag` | `Fog`, `Sky`, `Particles` |
| `ps2::Bounds` | a box lined up with the world's axes: `center`, `half_size` |
| `std::optional<T>` | maybe nothing: `position_of` gives `std::nullopt` if the object is gone |
| `ps2::Vec3` | `x`, `y`, `z`; `+ - *`, `dot`, `cross`, `length`, `distance`, `normalized` |
| `ps2::Quat` | a rotation: `from_rotation_y(radians)`, `inverse()`, `q * v` turns a point, `a * b` |
| `ps2::Transform` | `translation`, `rotation`, `scale`, `forward()` |
| `ps2::radians(deg)`, `ps2::degrees(rad)` | angles |

Y is up and forward is -Z, as in Bevy and Blender's glTF export.

## How it works

The engine describes itself to C++ as a table of plain C functions (`Ps2Api` in
`include/ps2/engine.h`), and each class describes itself to the engine as another
(`Ps2Class`), made for you by `PS2_CLASS`. Only numbers, flat structs and text
cross between them, so calls cost a few nanoseconds. An exception thrown in a
callback is caught and logged instead of crashing the editor; a bad pointer can
still crash it.

For now the test level compiles its C++ into its Rust binaries (`test_level/build.rs`,
with g++ on Linux and Visual Studio's compiler on Windows). Building a game as
its own DLL is [roadmap/CPP.md](../roadmap/CPP.md) step 3.
