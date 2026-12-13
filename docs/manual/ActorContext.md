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
| [Screen](#screen) | `set_vhs`, `set_draw_mode`, `draw_mode`, `set_show_flag`, `show_flag`, `show_widget`, `hide_widget`, `set_text` |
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

The engine doesn't do anything with E by itself: what E does is the game's, made
from [`look_ray`](#look_ray), tags and this (see the example there).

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

### add_tag

**Syntax**
```rust
ctx.add_tag(entity: Entity, tag: &str)
```
Gives the object a tag, until Play stops. For a state others can see without
knowing the class: a door tagged `Open` while it's open. Nothing if it has it
already or is gone.

**Example**
```rust
ctx.add_tag(ctx.entity(), "Open");
```

**Unity:** setting `gameObject.tag` · **Unreal:** `Tags.Add`, `AddGameplayTag`

### remove_tag

**Syntax**
```rust
ctx.remove_tag(entity: Entity, tag: &str)
```
Takes that exact tag off the object, until Play stops; tags under it stay
(`Item` doesn't take off `Item.Key`).

**Example**
```rust
ctx.remove_tag(ctx.entity(), "Open");
```

**Unity:** setting `gameObject.tag` · **Unreal:** `Tags.Remove`, `RemoveGameplayTag`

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
if event == "use" {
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

## Rays and the view

What the player looks at and where things are, for the game's own E, picking up,
shooting, a monster checking the floor. These are general (rule 13): the engine
has no "use" or "pick up" of its own; a game writes those from them. The
Apartment's `Hands` class (`test_level/src/Hands.cpp`) is a whole example: E on
a `Door` sends it `"use"`, E on a `Pickup` carries it in front of the view.

A [`Hit`](#hit) says what a ray hit.

### Hit

**Syntax**
```rust
pub struct Hit {
    pub object: Entity,     // the level object, its root as in the Outliner
    pub point: Vec3,        // where the ray hit it
    pub normal: Vec3,       // the way that surface faces, length 1
    pub distance: f32,      // from the start of the ray
    pub tags: Vec<String>,  // the object's tags
}
```
In C++ `ps2::Hit` has the same, without `tags`: ask [`has_tag`](#has_tag).

**Unity:** `RaycastHit` · **Unreal:** `FHitResult`

### ray

**Syntax**
```rust
ctx.ray(from: Vec3, direction: Vec3, max: f32) -> Option<Hit>
```
The first solid thing along a ray from `from`, up to `max` metres. This actor's
own object is left out. `direction` needn't be length 1; `None` if it's zero, or
nothing is hit.

**Example**
```rust
let from = ctx.position() + Vec3::Y;
if let Some(hit) = ctx.ray(from, Vec3::NEG_Y, 3.0) {
    // How high it is above the floor.
    let height = hit.distance - 1.0;
}
```

**Unity:** `Physics.Raycast` · **Unreal:** `LineTraceByChannel` ("Ignore Self" on)

### ray_ignoring

**Syntax**
```rust
ctx.ray_ignoring(from: Vec3, direction: Vec3, max: f32, ignore: &[Entity]) -> Option<Hit>
```
[`ray`](#ray), also leaving out the objects in `ignore`.

**Unity:** `Physics.Raycast` with a layer mask · **Unreal:** `ActorsToIgnore`

### look_ray

**Syntax**
```rust
ctx.look_ray(max: f32) -> Option<Hit>
```
What the player looks at: a ray from their eyes the way they look, up to `max`
metres, leaving out the player. The ray for a "press E" of your own.

**Example**
```rust
// In the game's player class: E on a door tells it to open.
if let Some(hit) = ctx.look_ray(2.5) {
    if ctx.has_tag(hit.object, "Door") && ctx.key_just_pressed(KeyCode::KeyE) {
        ctx.send(hit.object, "use");
    }
}
```

**Unity:** `Physics.Raycast(Camera.main.ScreenPointToRay(...))` · **Unreal:**
`LineTraceByChannel` from `GetPlayerViewPoint`

### view_transform

**Syntax**
```rust
ctx.view_transform() -> Transform
```
Where the player's view is and the way it faces (`.forward()`). In first person,
the eyes. To keep something in front of the view, [`attach`](#attach) it to
[`view`](#view) instead: it then moves the same frame as the camera.

**Example**
```rust
let view = ctx.view_transform();
let held_at = view.translation + view.forward() * 0.6;
```

**Unity:** `Camera.main.transform` · **Unreal:** `GetPlayerViewPoint`

### set_solid

**Syntax**
```rust
ctx.set_solid(entity: Entity, solid: bool)
```
Whether the object collides, until Play stops. Not solid, the player walks
through it and rays miss it: a thing being carried. A physics prop that isn't
solid falls through the floor.

**Example**
```rust
ctx.set_solid(held, false); // picked up
```

**Unity:** `Collider.enabled` · **Unreal:** `SetActorEnableCollision`

### bounds_of

**Syntax**
```rust
ctx.bounds_of(entity: Entity) -> Option<Bounds>

pub struct Bounds {
    pub center: Vec3,
    pub half_size: Vec3, // from the center to a side, along each axis
}
```
The box its meshes fill in the world, lined up with the world's axes: how big a
thing is, where its bottom is. `None` if it has no meshes yet (a model still
loading) or is gone. Particles are left out. In C++ it's `ps2::Bounds`.

**Example**
```rust
if let Some(bounds) = ctx.bounds_of(ctx.entity()) {
    let bottom = bounds.center.y - bounds.half_size.y;
}
```

**Unity:** `Renderer.bounds` · **Unreal:** `GetActorBounds`

### overlap_box

**Syntax**
```rust
ctx.overlap_box(center: Vec3, half_size: Vec3, rotation: Quat, ignore: &[Entity]) -> Vec<Entity>
```
The solid objects in a box, nearest first: is there room to put something down,
is anyone in a doorway. `half_size` is half the box's size along each of its own
axes, turned by `rotation`. Characters count. This actor's own object, those in
`ignore`, destroyed ones and those that aren't solid are left out. Models collide
by their surface, so a box wholly inside one, not touching it, finds nothing.

**Example**
```rust
// Room for a 30 cm box on the floor in front?
let spot = ctx.position() + Vec3::new(0.0, 0.16, -1.0);
let free = ctx.overlap_box(spot, Vec3::splat(0.15), Quat::IDENTITY, &[]).is_empty();
```

**Unity:** `Physics.OverlapBox` · **Unreal:** `BoxOverlapActors`

---

## Attaching

One object follows another: something carried in front of the view, a torch in
a hand, a lamp on a moving lift. What's attached moves the same frame as what
it's attached to.

### view

**Syntax**
```rust
ctx.view() -> Option<Entity>
```
The player's view, the camera they see through, as something to
[`attach`](#attach) to: what's attached to it stays in the same place on screen.
`None` if there's no player camera.

**Unity:** `Camera.main` · **Unreal:** the player's `UCameraComponent`

### attach

**Syntax**
```rust
ctx.attach(child: Entity, parent: Entity, offset: Transform)
```
Attaches `child` to `parent`, `offset` from it in the parent's own directions
(−Z ahead, +Y up). From then on it moves and turns with it, until
[`detach`](#detach) or Play stops. While attached, its transform is `offset`,
relative to the parent. Nothing if either is gone, or `parent` is attached to
`child`. Make a carried thing not solid ([`set_solid`](#set_solid)) so the
player doesn't bump into it.

**Example**
```rust
// Carried below the middle of the view, half a metre ahead.
if let Some(view) = ctx.view() {
    ctx.attach(held, view, Transform::from_xyz(0.0, -0.2, -0.5));
}
```

**Unity:** `transform.SetParent` · **Unreal:** `AttachToActor`, `AttachToComponent`

### detach

**Syntax**
```rust
ctx.detach(child: Entity)
```
Lets go of an attached object where it is now in the world. Nothing if it isn't
attached.

**Unity:** `transform.SetParent(null)` · **Unreal:** `DetachFromActor` (Keep World)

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
// Picked up the camcorder: everything is seen through it now.
ctx.set_vhs(Some(VhsLook::camcorder()));
```

**Unity:** a Volume with post-processing + a Canvas · **Unreal:** a post-process
material + a UMG widget on the viewport

### set_draw_mode

**Syntax**
```rust
ctx.set_draw_mode(mode: DrawMode)
ctx.draw_mode() -> DrawMode
```
How surfaces are drawn, until Play stops: the same choice as the viewport
toolbar's view mode. For a debug key, or a "see the level's bones" effect.

| `DrawMode` | Draws |
|---|---|
| `Lit` | as in the game (the default) |
| `Unlit` | textures and colours only, no light or fog |
| `Wireframe` | only the edges of the triangles, on black |
| `LitWireframe` | as in the game, with the edges on top |
| `LightingOnly` | the light alone, on white surfaces |
| `LightComplexity` | how many dynamic lights reach each surface: black none, then blue, green, yellow, red, white for 5 or more |
| `Collision` | only what's solid: blue stays put, orange is a physics prop |
| `VertexColors` | the colours stored in the meshes' vertices |
| `BakedLighting` | the baked light alone, without dynamic lights or the flashlight |

`DrawMode::from_name("lighting only")` finds one by name.

**Example**
```rust
if ctx.key_just_pressed(KeyCode::F6) {
    let next = if ctx.draw_mode() == DrawMode::Wireframe { DrawMode::Lit } else { DrawMode::Wireframe };
    ctx.set_draw_mode(next);
}
```

**Unity:** Scene view draw modes (editor only) · **Unreal:** the `viewmode`
console command (`ExecuteConsoleCommand`) · **Godot:** `Viewport.debug_draw`

### set_show_flag

**Syntax**
```rust
ctx.set_show_flag(flag: ShowFlag, on: bool)
ctx.show_flag(flag: ShowFlag) -> bool
```
Whether `ShowFlag::Fog`, `ShowFlag::Sky` or `ShowFlag::Particles` are drawn,
until Play stops. The level's settings stay as they are: World Settings' fog is
only not drawn.

**Example**
```rust
// Stepped into the dream: no fog, no rain.
ctx.set_show_flag(ShowFlag::Fog, false);
ctx.set_show_flag(ShowFlag::Particles, false);
```

**Unity:** `RenderSettings.fog` · **Unreal:** the `show fog` console command,
`FEngineShowFlags`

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
Widget Designer), outline included. `widget` is one from
[`show_widget`](#show_widget), or a widget placed in the level (its object: a
keypad showing what's typed). It stays when the widget is built again, such as
when its file is saved while playing, and goes when Play stops. Nothing happens
if the widget is gone.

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
