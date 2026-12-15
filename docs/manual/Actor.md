# Actor

`ps2_engine::actor::Actor`, in `use ps2_engine::prelude::*`

A class of game object: a door, a monster, a puzzle. You write a struct, give it
`impl Actor`, and every object in the level with that class gets its own copy
while playing. Its fields show up in the editor under **Details > Actor class**.

**Unity:** `MonoBehaviour` · **Unreal:** `AActor`

## Writing a class

```rust
use bevy::prelude::*;
use ps2_engine::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Component, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lamp {
    /// Shown and saved in Details.
    on: bool,
    /// Play state only: not shown, not saved.
    #[serde(skip)]
    switched: u32,
}

impl Actor for Lamp {
    fn on_event(&mut self, _ctx: &mut ActorContext, name: &str, _from: Entity) {
        if name == "use" {
            self.on = !self.on;
            self.switched += 1;
        }
    }
}
```

There's no event for E: the engine doesn't decide what E does (rule 13). A
game's own class does it, with [`physics.cast_ray`](ActorContext.md#physicscast_ray) and tags,
and tells the object with an event such as `"use"`, as the Apartment's `Hands`
does.

| Needed | Why |
|---|---|
| `#[derive(Component, Default, Serialize, Deserialize)]` | The engine stores it on the object, makes it, and saves its fields |
| `#[serde(default)]` | Fields not in the level file get their default |
| `#[serde(skip)]` on a field | Not shown in Details or saved; for things that only matter while playing |
| `#[require(Character)]` or `#[require(Pawn)]` | Built on another class (C++: `class Stalker : public ps2::Character`) |

## Fields

Every field that isn't `#[serde(skip)]` is shown in **Details > Actor class** and
saved in the level where it differs from the class's default. What Details shows
depends on its type:

| Rust field | C++ field | In Details |
|---|---|---|
| `f32` | `float` | a number box |
| `i32` | `int` | a number box, whole numbers |
| `bool` | `bool` | a check box |
| `String` | `std::string` | a text box; with `sound` in its name, a sound picker |
| `Vec<f32>`, `Vec<i32>`, `Vec<bool>`, `Vec<String>` | `std::vector<float>`, `std::vector<int>`, `std::vector<bool>`, `std::vector<std::string>` | an array: **N Array elements** with **+** and a bin, a row per element (**Index [ 0 ]**...) of the kind above, each with Insert / Delete / Duplicate and a handle to drag it |
| anything else (`Vec3`, a struct) | none | "set in code": saved, not edited |

### Arrays

**Syntax**
```rust
pub lines: Vec<String>,
```
A field that's a list of numbers, whole numbers, true / false or texts. Details
knows what its elements are even when the default is empty (an empty
`Vec<f32>` gets number boxes), and the level saves it as a list (`"delays":
[0.5, 2.0]`). Empty and repeated elements are kept as they are. A `Vec<String>`
with `sound` in its name is a list of sound pickers. A list of anything else
(`Vec<Vec3>`, `Vec<(f32, f32)>`) is "set in code".

**Example**
```rust
#[derive(Component, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Siren {
    /// Seconds between wails, one after the other.
    delays: Vec<f32>,
    wail_sounds: Vec<String>,
}
```
The Apartment's `Notice` (C++) has its `lines` as such an array.

**Unity:** a `[SerializeField] List<float>` · **Unreal:** `UPROPERTY(EditAnywhere) TArray<float>`

## Registering

### add_actor

**Syntax**
```rust
app.add_actor::<T>()
```
Makes the class available to levels and the editor, under the struct's name. Call
it in your game's plugin (`test_level/src/lib.rs` for the test level).

**Example**
```rust
app.add_actor::<Lamp>();
```

**Unity:** nothing needed · **Unreal:** `UCLASS()`

## Events

All of them are optional. Each gets [`ctx`](ActorContext.md), the way to reach
the rest of the game through its groups (`ctx.transform()`, `ctx.tags()`...). In
C++ the same events are overridden without `ctx`, and the groups are members of
the class (see [C++](Cpp.md)).

### on_begin

**Syntax**
```rust
fn on_begin(&mut self, ctx: &mut ActorContext)
```
Runs once, when Play starts or when the actor is spawned while playing.

**Example**
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    ctx.timers().after(5.0, Self::scare); // self.scare(ctx) in 5 seconds
}
```

**Unity:** `Start` · **Unreal:** `AActor::BeginPlay`

### on_tick

**Syntax**
```rust
fn on_tick(&mut self, ctx: &mut ActorContext, dt: f32)
```
Runs every frame while playing; `dt` is the seconds since the last frame. Multiply
speeds by it, so they don't depend on the frame rate.

**Example**
```rust
fn on_tick(&mut self, ctx: &mut ActorContext, dt: f32) {
    let mut t = ctx.transform().get();
    t.rotate_y(1.0 * dt); // one radian per second
    ctx.transform().set(t);
}
```

**Unity:** `Update` · **Unreal:** `AActor::Tick(float DeltaSeconds)`

### TICKS

**Syntax**
```rust
const TICKS: bool = false;
```
Put inside `impl Actor` for classes without an `on_tick`, so the engine doesn't
call it every frame. Default `true`. C++: `static constexpr bool ticks = false;`.

**Unreal:** `PrimaryActorTick.bCanEverTick = false`

### on_event

**Syntax**
```rust
fn on_event(&mut self, ctx: &mut ActorContext, name: &str, from: Entity)
```
Another actor called [`events.send`](ActorContext.md#eventssend) on this one, or an
`EventZone` in the level sent it. A widget's button calls the function given to
[`widgets.on_clicked`](ActorContext.md#widgetson_clicked) instead. Events are plain text, so they can be typed in
the editor. Something later from the actor itself is a
[timer](ActorContext.md#timers) calling one of its functions instead.

**Example**
```rust
fn on_event(&mut self, ctx: &mut ActorContext, name: &str, _from: Entity) {
    match name {
        "lights_off" => self.on = false,
        "scare" => { ctx.sound().play(&self.scream); }
        _ => {}
    }
}
```

**Unity:** `SendMessage` receiver · **Unreal:** none as one event: custom events,
interface calls

### on_end

**Syntax**
```rust
fn on_end(&mut self, ctx: &mut ActorContext)
```
Runs when Play stops or the actor is removed ([`world.despawn`](ActorContext.md#worlddespawn)).
Stop puts the level back by itself; use this for things outside it, such as a
sound that should stop.

**Unity:** `OnDestroy` · **Unreal:** `AActor::EndPlay`

### on_move_done

**Syntax**
```rust
fn on_move_done(&mut self, ctx: &mut ActorContext, how: MoveEnd)
```
For classes built on [`Character`](Characters.md): a move started with
[`nav.move_to`](ActorContext.md#navmove_to) or `move_to_object` ended. `how` is
`MoveEnd::Arrived`, `Blocked` (something in the way) or `Stopped`
([`nav.stop()`](ActorContext.md#navstop), or the object it went to was removed).
It comes in the movement part of the frame, after every `on_tick`. In C++,
`void on_move_done(ps2::MoveEnd how) override` on a `ps2::Character`.

**Example**
```rust
fn on_move_done(&mut self, _ctx: &mut ActorContext, how: MoveEnd) {
    self.chasing = false;
    if how == MoveEnd::Blocked {
        // Something in the way: try again next frame.
    }
}
```

**Unity:** none (check `NavMeshAgent.remainingDistance`) · **Unreal:**
`AAIController::OnMoveCompleted(RequestID, Result)`

### on_overlap_begin

**Syntax**
```rust
fn on_overlap_begin(&mut self, ctx: &mut ActorContext, other: Entity)
```
Something came into the [collision volume](ActorContext.md#collisionvolume) on
this actor's object; `other` is that object (its root, as in the Outliner). What
counts is set on the volume (anything solid but Static walls and floors, only
characters, only a tag). It
comes once a frame at most for each, after the characters move, and only while
playing; what's already in the volume when play starts comes in too. When several
come in at once, each is in [`physics.overlapping()`](ActorContext.md#physicsoverlapping-overlapping_of)
by its own event; one removed by an earlier event never comes in. Only the
class on the volume's object hears it: unlike Unreal, where both actors get
`NotifyActorBeginOverlap`, the object that walked in isn't told (give it a volume
of its own if it should be; volumes don't notice each other). In C++,
`void on_overlap_begin(ps2::Entity other) override`.

**Example**
```rust
// An event zone: the player walked in.
fn on_overlap_begin(&mut self, ctx: &mut ActorContext, other: Entity) {
    if Some(other) == ctx.world().player_pawn() {
        if let Some(door) = ctx.world().find(&self.door) {
            ctx.events().send(door, "close");
        }
    }
}
```

**Unity:** `OnTriggerEnter` · **Unreal:** `AActor::NotifyActorBeginOverlap`
(`OnActorBeginOverlap`; per component `OnComponentBeginOverlap`)

### on_overlap_end

**Syntax**
```rust
fn on_overlap_end(&mut self, ctx: &mut ActorContext, other: Entity)
```
Something left the volume: it moved out, it was removed
([`world.despawn`](ActorContext.md#worlddespawn)), it stopped counting (its
collision or tag), or the volume was taken away. Nothing comes when Play stops.
In C++, `void on_overlap_end(ps2::Entity other) override`.

**Example**
```rust
fn on_overlap_end(&mut self, ctx: &mut ActorContext, other: Entity) {
    if ctx.physics().overlapping().is_empty() {
        self.on = false; // the last one left
    }
    let _ = other;
}
```

**Unity:** `OnTriggerExit` · **Unreal:** `AActor::NotifyActorEndOverlap`
(`OnActorEndOverlap`; per component `OnComponentEndOverlap`)
