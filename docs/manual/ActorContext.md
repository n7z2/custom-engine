# ActorContext

`ps2_engine::actor::ActorContext`, in `use ps2_engine::prelude::*`

`ctx` in every [Actor](Actor.md) callback. Everything an actor does to itself,
the player or the rest of the level goes through it.

**Unity:** `this`, `gameObject`, `Time`, `Input`, `GameObject.Find` ·
**Unreal:** `AActor` functions, `UGameplayStatics`, `GetWorld()`

| Group | Functions |
|---|---|
| [This actor](#this-actor) | `entity`, `transform`, `set_transform`, `position` |
| [Time](#time) | `dt`, `time` |
| [Input](#input) | `key_pressed`, `key_just_pressed` |
| [Other objects](#other-objects) | `find`, `player`, `get`, `get_mut`, `position_of`, `distance_to` |
| [Tags](#tags) | `has_tag`, `tags_of`, `find_tagged`, `find_all_tagged` |
| [Adding and removing](#adding-and-removing) | `spawn`, `destroy` |
| [Events and timers](#events-and-timers) | `send`, `after` |
| [Sound](#sound) | `play_sound`, `play_sound_with`, `start_sound`, `stop_sound` |
| [Characters](#characters) | `walk`, `walk_to` |
| [Seeing](#seeing) | `can_see`, `seen_by_player` |
| [Screen](#screen) | `set_vhs`, `show_widget`, `hide_widget`, `set_text` |
| [Anything else](#world) | `world` |

---

## This actor

### entity

**Syntax**
```rust
ctx.entity() -> Entity
```
This actor's own object. Pass it to other functions, or store it in another
actor so it can send events back.

**Unity:** `gameObject` · **Unreal:** `this`

### transform

**Syntax**
```rust
ctx.transform() -> Transform
```
Where this actor is, how it's turned and its size. A copy: change it, then give
it back with `set_transform`.

**Unity:** `transform` · **Unreal:** `GetActorTransform()`

### set_transform

**Syntax**
```rust
ctx.set_transform(transform: Transform)
```
Moves, turns or sizes this actor.

**Example**
```rust
let mut t = ctx.transform();
t.translation.y += 0.5 * ctx.dt(); // rises half a metre a second
ctx.set_transform(t);
```

**Unity:** setting `transform.position` · **Unreal:** `SetActorTransform()`

### position

**Syntax**
```rust
ctx.position() -> Vec3
```
Where this actor is, in metres. Y is up.

**Unity:** `transform.position` · **Unreal:** `GetActorLocation()`

---

## Time

### dt

**Syntax**
```rust
ctx.dt() -> f32
```
Seconds since the last frame. Multiply speeds by it in `tick`.

**Unity:** `Time.deltaTime` · **Unreal:** `DeltaSeconds` in `Tick`

### time

**Syntax**
```rust
ctx.time() -> f32
```
Seconds since the program started.

**Example**
```rust
let glow = (ctx.time() * 3.0).sin() * 0.5 + 0.5; // 0 to 1 and back
```

**Unity:** `Time.time` · **Unreal:** `GetWorld()->GetTimeSeconds()`

---

## Input

### key_pressed

**Syntax**
```rust
ctx.key_pressed(key: KeyCode) -> bool
```
`true` every frame while the key is held.

**Example**
```rust
if ctx.key_pressed(KeyCode::KeyQ) {
    // lean, while Q is held
}
```

**Unity:** `Input.GetKey` · **Unreal:** `IsInputKeyDown`

### key_just_pressed

**Syntax**
```rust
ctx.key_just_pressed(key: KeyCode) -> bool
```
`true` only in the frame the key went down.

**Unity:** `Input.GetKeyDown` · **Unreal:** `WasInputKeyJustPressed`

E for using things is handled by the engine: write [`interact`](Actor.md#interact)
instead of checking E yourself.

---

## Other objects

### find

**Syntax**
```rust
ctx.find(name: &str) -> Option<Entity>
```
The first object in the level with this name in the Outliner, or `None`.
Best with the name in a field of the class, so it's chosen in the editor.

**Example**
```rust
if let Some(door) = ctx.find(&self.door) {
    ctx.send(door, "open");
}
```

**Unity:** `GameObject.Find` · **Unreal:** `UGameplayStatics::GetAllActorsOfClass` + name

### player

**Syntax**
```rust
ctx.player() -> Option<Entity>
```
The character the player controls.

**Unity:** `GameObject.FindWithTag("Player")` · **Unreal:** `GetPlayerCharacter()`

### get

**Syntax**
```rust
ctx.get::<C>(entity: Entity) -> Option<&C>
```
Reads a component of any object: another actor's class, its `Transform`, a
`Character`'s settings. `None` if it doesn't have one.

**Example**
```rust
let speed = ctx.get::<Character>(other).map_or(0.0, |c| c.walk_speed);
```

**Unity:** `GetComponent<T>()` · **Unreal:** `Cast<T>()`, `FindComponentByClass<T>()`

### get_mut

**Syntax**
```rust
ctx.get_mut::<C>(entity: Entity) -> Option<Mut<C>>
```
Like `get`, but you can change it.

**Example**
```rust
let me = ctx.entity();
if let Some(mut character) = ctx.get_mut::<Character>(me) {
    character.walk_speed = 4.0;
}
```

### position_of

**Syntax**
```rust
ctx.position_of(entity: Entity) -> Option<Vec3>
```
Where another object is. `None` if it's gone.

**Unreal:** `OtherActor->GetActorLocation()`

### distance_to

**Syntax**
```rust
ctx.distance_to(entity: Entity) -> f32
```
Metres from this actor to another object. Infinite if it's gone.

**Example**
```rust
if let Some(player) = ctx.player() {
    if ctx.distance_to(player) < 2.0 {
        ctx.send(ctx.entity(), "too_close");
    }
}
```

**Unity:** `Vector3.Distance` · **Unreal:** `GetDistanceTo()`

---

## Tags

Words an object is found by, any number of them: `Door`, `Pickup`, `Readable`,
`Enemy`. They're set in the object's Details, under **Tags** (type one and press
Enter; a comma or a space starts the next one), and saved in the level.

A tag can have parts, with dots: `Item.Key.Red`. Asking for a tag also finds the
ones under it, as Unreal's Gameplay Tags do: `Item.Key` finds `Item.Key.Red` and
`Item.Key.Blue`, and `Item` finds both too. It doesn't find `Item.Keypad`. Upper
and lower case count: `door` isn't `Door`.

### has_tag

**Syntax**
```rust
ctx.has_tag(entity: Entity, tag: &str) -> bool
```
Whether the object has `tag`, or a tag under it. False if it's gone.

**Example**
```rust
fn on_event(&mut self, ctx: &mut ActorContext, event: &str, from: Entity) {
    if event == "touched" && ctx.has_tag(from, "Item.Key") {
        ctx.send(ctx.entity(), "unlock");
    }
}
```

**Unity:** `CompareTag` · **Unreal:** `ActorHasTag`, `HasMatchingGameplayTag`

### tags_of

**Syntax**
```rust
ctx.tags_of(entity: Entity) -> Vec<String>
```
The object's tags, in the order they are in its Details. Empty if it has none or
it's gone.

**Unity:** `gameObject.tag` · **Unreal:** `Actor->Tags`

### find_tagged

**Syntax**
```rust
ctx.find_tagged(tag: &str) -> Option<Entity>
```
The first object in the Outliner with `tag` (or one under it), or `None`.

**Example**
```rust
if let Some(phone) = ctx.find_tagged("Phone") {
    ctx.start_sound(phone);
}
```

**Unity:** `GameObject.FindWithTag` · **Unreal:** `GetActorOfClassWithTag`

### find_all_tagged

**Syntax**
```rust
ctx.find_all_tagged(tag: &str) -> Vec<Entity>
```
Every object with `tag` (or one under it), in the Outliner's order. Objects
taken away with [`destroy`](#destroy) aren't in it.

**Example**
```rust
for candle in ctx.find_all_tagged("Candle") {
    ctx.send(candle, "blow_out");
}
```

**Unity:** `GameObject.FindGameObjectsWithTag` · **Unreal:** `GetAllActorsWithTag`

---

## Adding and removing

### spawn

**Syntax**
```rust
ctx.spawn(data: &LevelObjectData) -> Entity
```
Adds an object to the level, as if placed in the editor. It's removed again when
Play stops.

**Example**
```rust
let kind = ObjectKind::Mannequin;
let at = Transform::from_translation(ctx.position() + Vec3::X);
let ghost = ctx.spawn(&LevelObjectData::new("Ghost", at, kind));
```

**Unity:** `Instantiate` · **Unreal:** `SpawnActor`

### destroy

**Syntax**
```rust
ctx.destroy(entity: Entity)
```
Removes an object, with its children, until Play stops. Its `end_play` runs.

**Unity:** `Destroy` · **Unreal:** `Destroy()`

---

## Events and timers

### send

**Syntax**
```rust
ctx.send(to: Entity, event: &str)
```
Calls [`on_event`](Actor.md#on_event) of another actor next frame. Placed sounds
understand `play` and `stop`; see each class for its events.

**Unity:** `SendMessage` · **Unreal:** calling an interface or custom event

### after

**Syntax**
```rust
ctx.after(seconds: f32, event: &str)
```
Calls this actor's own `on_event` in `seconds`, with `from` set to itself.

**Example**
```rust
fn interact(&mut self, ctx: &mut ActorContext, _by: Entity) {
    ctx.after(2.0, "close_again");
}
```

**Unity:** `Invoke` · **Unreal:** `SetTimer`, the Delay node

---

## Sound

### play_sound

**Syntax**
```rust
ctx.play_sound(sound: &str) -> Option<Entity>
```
Plays a sound once, at this actor. `sound` is a file in `assets/` or a folder
(then a random file from it). Make it a field with `sound` in its name, so it's
chosen in Details. Gives back the voice, for `stop_sound`; nothing plays if
`sound` is empty.

**Example**
```rust
/// Sound file or folder.
knock_sound: String,
// …
ctx.play_sound(&self.knock_sound);
```

**Unity:** `AudioSource.PlayOneShot` · **Unreal:** `PlaySoundAtLocation`

### play_sound_with

**Syntax**
```rust
ctx.play_sound_with(sound: SoundSource, place: SoundPlace) -> Option<Entity>
```
Plays a sound with your own settings (volume, pitch, falloff…), anywhere. See
[Sound](Sound.md).

**Example**
```rust
let mut sound = SoundSource::once(&self.whisper);
sound.volume = 0.5;
ctx.play_sound_with(sound, SoundPlace::Everywhere);
```

### start_sound

**Syntax**
```rust
ctx.start_sound(object: Entity)
```
Starts a sound object placed in the level, such as one with **Starts with the
game** turned off.

**Example**
```rust
if let Some(radio) = ctx.find(&self.radio) {
    ctx.start_sound(radio);
}
```

**Unity:** `AudioSource.Play` · **Unreal:** `UAudioComponent::Play`

### stop_sound

**Syntax**
```rust
ctx.stop_sound(what: Entity, seconds: f32)
```
Fades out over `seconds`: a voice from `play_sound`, or everything playing from
an object.

**Unity:** `AudioSource.Stop` · **Unreal:** `FadeOut`

---

## Characters

For classes built on [`Character`](Characters.md) (`#[require(Character)]`).

### walk

**Syntax**
```rust
ctx.walk(direction: Vec3)
```
Walks that way until told otherwise. Length 1 is full speed, 0 stops.

**Unity:** `CharacterController.Move` · **Unreal:** `AddMovementInput`

### walk_to

**Syntax**
```rust
ctx.walk_to(point: Vec3, stop_at: f32)
```
Walks straight at a point, stopping within `stop_at` metres of it. Call it every
frame. It doesn't find its way around walls yet.

**Example**
```rust
fn tick(&mut self, ctx: &mut ActorContext) {
    if let Some(at) = ctx.player().and_then(|p| ctx.position_of(p)) {
        ctx.walk_to(at, 1.2);
    }
}
```

**Unity:** `NavMeshAgent.SetDestination` · **Unreal:** `MoveToLocation`

---

## Seeing

### can_see

**Syntax**
```rust
ctx.can_see(target: Entity) -> bool
```
Nothing solid between this actor's eyes and the target's. Doesn't check which
way it's facing.

**Unreal:** `LineOfSightTo`

### seen_by_player

**Syntax**
```rust
ctx.seen_by_player() -> bool
```
This actor is on the player's screen and nothing solid is in the way. For
monsters that only move when you don't look.

**Example**
```rust
fn tick(&mut self, ctx: &mut ActorContext) {
    if ctx.seen_by_player() {
        ctx.walk(Vec3::ZERO); // freeze
    }
}
```

**Unity:** `Renderer.isVisible` + `Physics.Linecast` · **Unreal:** `WasRecentlyRendered` + line trace

---

## Screen

### set_vhs

**Syntax**
```rust
ctx.set_vhs(look: Option<VhsLook>)
```
Puts a [VHS look](Vhs.md) on what the player sees, such as a camcorder's REC,
clock and battery, or takes it off with `None`. It's taken off by itself when
Play stops.

**Example**
```rust
fn interact(&mut self, ctx: &mut ActorContext, _by: Entity) {
    // Picked up the camcorder: everything is seen through it now.
    ctx.set_vhs(Some(VhsLook::camcorder()));
}
```

**Unity:** a Volume with post-processing + a Canvas · **Unreal:** a post-process
material + a UMG widget on the viewport

### show_widget

**Syntax**
```rust
ctx.show_widget(widget: &str, space: WidgetSpace) -> Entity
```
Shows a [widget file](Widget.md) from `assets/` and gives back its **handle**, for
`set_text` and `hide_widget`. `WidgetSpace::Screen` draws it over the player's view,
in front of World Settings' screen widgets; later ones are in front of earlier ones.
It shows as soon as there's a player view, so it can be called in `begin_play`. It
goes by itself when Play stops. Best keep the path in a field of the class, so it's
chosen in the editor.

**Example**
```rust
fn begin_play(&mut self, ctx: &mut ActorContext) {
    self.shown = Some(ctx.show_widget(&self.widget, WidgetSpace::Screen));
}
```

**Unity:** `Instantiate` a Canvas prefab · **Unreal:** `CreateWidget` + `AddToViewport`

### hide_widget

**Syntax**
```rust
ctx.hide_widget(widget: Entity)
```
Takes away a widget shown with `show_widget`. Nothing happens if it's already gone,
or if `widget` is anything else.

**Unity:** `Destroy` the canvas · **Unreal:** `RemoveFromParent`

### set_text

**Syntax**
```rust
ctx.set_text(widget: Entity, part: &str, text: &str)
```
Puts `text` in the widget's text elements named `part` (the name given in the
Widget Designer), outline included. It stays when the widget is built again, such
as when its file is saved while playing. Nothing happens if the widget is gone.

**Example**
```rust
fn tick(&mut self, ctx: &mut ActorContext) {
    let s = ctx.time() as u32;
    let clock = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    if let Some(shown) = self.shown {
        ctx.set_text(shown, "Clock", &clock);
    }
}
```

**Unity:** `textComponent.text = ...` · **Unreal:** `SetText` on a bound `UTextBlock`

---

## World

### world

**Syntax**
```rust
ctx.world // &mut World
```
The whole Bevy world, for anything this page doesn't cover yet. Code that needs
it often is a sign a function is missing here: add it to the engine (see
[RULES.md](../RULES.md), rule 2).

**Unity / Unreal:** `GetWorld()`
