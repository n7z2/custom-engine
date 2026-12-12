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
    fn interact(&mut self, _ctx: &mut ActorContext, _by: Entity) {
        self.on = !self.on;
        self.switched += 1;
    }
}
```

| Needed | Why |
|---|---|
| `#[derive(Component, Default, Serialize, Deserialize)]` | The engine stores it on the object, makes it, and saves its fields |
| `#[serde(default)]` | Fields not in the level file get their default |
| `#[serde(skip)]` on a field | Not shown in Details or saved; for things that only matter while playing |
| `#[require(Character)]` | Built on another class (Unreal: `class AStalker : public ACharacter`) |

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

## Callbacks

All of them are optional. Each gets [`ctx`](ActorContext.md), the way to reach
the rest of the game.

### begin_play

**Syntax**
```rust
fn begin_play(&mut self, ctx: &mut ActorContext)
```
Runs once, when Play starts or when the actor is spawned while playing.

**Example**
```rust
fn begin_play(&mut self, ctx: &mut ActorContext) {
    ctx.after(5.0, "scare"); // on_event("scare") in 5 seconds
}
```

**Unity:** `Start` · **Unreal:** `BeginPlay`

### tick

**Syntax**
```rust
fn tick(&mut self, ctx: &mut ActorContext)
```
Runs every frame while playing. Use [`ctx.dt()`](ActorContext.md#dt) for
movement, so speed doesn't depend on the frame rate.

**Example**
```rust
fn tick(&mut self, ctx: &mut ActorContext) {
    let mut t = ctx.transform();
    t.rotate_y(1.0 * ctx.dt()); // one radian per second
    ctx.set_transform(t);
}
```

**Unity:** `Update` · **Unreal:** `Tick`

### TICKS

**Syntax**
```rust
const TICKS: bool = false;
```
Put inside `impl Actor` for classes without a `tick`, so the engine doesn't call
it every frame. Default `true`.

**Unreal:** `PrimaryActorTick.bCanEverTick = false`

### interact

**Syntax**
```rust
fn interact(&mut self, ctx: &mut ActorContext, by: Entity)
```
The player looked at this object and pressed E. `by` is the player.

**Example**
```rust
fn interact(&mut self, ctx: &mut ActorContext, _by: Entity) {
    ctx.play_sound(&self.click_sound);
}
```

**Unreal:** an Interact interface function

### prompt

**Syntax**
```rust
fn prompt(&self) -> Option<String>
```
The text after "[E]" when the player looks at this object. `None` (the default)
shows no text, only the bigger crosshair.

**Example**
```rust
fn prompt(&self) -> Option<String> {
    Some(if self.open { "Close" } else { "Open" }.into())
}
```

**Unreal:** the text of an interaction widget

### on_event

**Syntax**
```rust
fn on_event(&mut self, ctx: &mut ActorContext, event: &str, from: Entity)
```
Another actor called [`ctx.send`](ActorContext.md#send) on this one, an
`EventZone` in the level sent it, or a timer from [`ctx.after`](ActorContext.md#after)
ran out (then `from` is this actor). Events are plain text, so they can be typed
in the editor.

**Example**
```rust
fn on_event(&mut self, ctx: &mut ActorContext, event: &str, _from: Entity) {
    match event {
        "lights_off" => self.on = false,
        "scare" => { ctx.play_sound(&self.scream); }
        _ => {}
    }
}
```

**Unity:** `SendMessage` receiver · **Unreal:** custom events, interface calls

### end_play

**Syntax**
```rust
fn end_play(&mut self, ctx: &mut ActorContext)
```
Runs when Play stops or the actor is destroyed. Stop puts the level back by
itself; use this for things outside it, such as a sound that should stop.

**Unity:** `OnDestroy` · **Unreal:** `EndPlay`
