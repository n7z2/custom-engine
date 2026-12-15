# ActorContext

`ps2_engine::actor::ActorContext`, in `use ps2_engine::prelude::*`

`ctx` in every [Actor](Actor.md) event. Everything an actor does to itself, the
player or the rest of the level goes through it, **grouped by system** (rule 16):
`ctx.transform().location()`, `ctx.tags().has(door, "Open")`,
`ctx.world().despawn(thing)`. Typing `ctx.tags().` shows everything tags can do.
A group is used up by one call, so write `ctx.tags()` again for the next.

In C++ the same groups are members of the class itself: `transform.location()`,
`tags.has(door, "Open")` (see [C++](Cpp.md)). Rust needs the `ctx` argument
because a struct can't hold the world while the world is being changed.

**Unity:** `this`, `gameObject`, `Time`, `Input`, `GameObject.Find` ·
**Unreal:** `AActor` functions, `UWorld`, `UGameplayStatics`

| Group | Functions | Unreal |
|---|---|---|
| [`me`](#me) | this actor's object | `this` |
| [`input`](#input) | `is_down`, `just_pressed` | `APlayerController` input |
| [`events`](#events) | `send` | custom events, interfaces |
| [`sound`](#sound) | `play`, `play_with`, `start`, `fade_out` | `UGameplayStatics` sound, `UAudioComponent` |
| [`widgets`](#widgets) | `create_on_screen`, `create_on_panel`, `create_on_camera`, `add`, `remove`, `find`, `set_text`, `set_font`, `set_shadow`, `set_visible`, `set_colour`, `set_image`, `set_progress`, `set_anchor`, `set_position`, `set_size`, `set_alignment`, `set_padding`, `set_gap`, `set_columns`, `set_outline`, `set_edge`, `set_corners`, `set_button_colours`, `on_clicked`, `set_checked`, `is_checked`, `is_hovered`, `set_value`, `value`, `set_range`, `set_hint`, `set_max_length`, `text`, `on_check_changed`, `on_value_changed`, `on_text_changed`, `on_text_committed`, `set_opacity`, `set_translation`, `play_blink`, `play_fade`, `play_move`, `stop_animations`, `is_animating`, `aim_pointer`, `press_pointer`, `release_pointer` | `CreateWidget`, widget components, `UWidgetInteractionComponent`, building UMG widgets in C++ |
| [`transform`](#transform) | `get`, `set`, `location`, `get_of`, `set_of`, `location_of`, `distance_to`, `bounds_of`, `attach`, `detach`, `set_attach_lag` | `AActor` transform and attachment, `USpringArmComponent` lag |
| [`world`](#world) | `delta_seconds`, `time_seconds`, `find`, `player_pawn`, `spawn`, `despawn`, `first_with_tag`, `all_with_tag` | `UWorld`, `UGameplayStatics` |
| [`tags`](#tags) | `has`, `all`, `add`, `remove` | `AActor::Tags` |
| [`components`](#components) | `get`, `get_mut` | `FindComponentByClass` |
| [`physics`](#physics) | `cast_ray`, `overlap_box`, `set_collision_enabled`, `set_volume`, `remove_volume`, `overlapping`, `overlapping_of`, `is_overlapping` | line traces, overlap queries, collision, Box / Sphere / Capsule Collision components |
| [`camera`](#camera) | `view_point`, `object`, `arm_object`, `arm_length`, `set_arm_length` | `APlayerCameraManager`, `USpringArmComponent` |
| [`light`](#light) | `add_spot_light`, `set_visible`, `is_visible`, `set_intensity`, `intensity`, `set_colour`, `colour`, `set_range`, `range`, `set_cone_angle`, `cone_angle` | `USpotLightComponent`, `ULightComponent` setters |
| [`screen`](#screen) | `set_vhs`, `set_draw_mode`, `draw_mode`, `set_show_flag`, `show_flag` | view modes, show flags, post-process |
| [`log`](#log) | `info`, `warning`, `error` | `UE_LOG` |
| [`motion`](#motion) | `add_input`, `control_rotation` | `APawn` movement input and control rotation |
| [`nav`](#nav) | `move_to`, `move_to_object`, `stop` | `AAIController` moves |
| [`movement`](#movement) | `max_walk_speed`, `set_max_walk_speed`, `max_walk_speed_of`, `set_max_walk_speed_of`, `jump`, `stop_jumping`, `orient_to_movement`, `set_orient_to_movement` | `UCharacterMovementComponent`, `ACharacter::Jump` |
| [`sight`](#sight) | `has_line_to`, `has_line_from` | `AController::LineOfSightTo` |
| [`rendering`](#rendering) | `was_drawn`, `was_drawn_of` | `AActor::WasRecentlyRendered` |
| [`timers`](#timers) | `after`, `every`, `cancel`, `is_active`, `remaining` | `FTimerManager` |
| [`settings`](#settings) | `set_screen_resolution`, `screen_resolution`, `desktop_resolution`, `supported_resolutions`, `set_window_mode`, `window_mode`, `set_frame_rate_limit`, `frame_rate_limit`, `set_vsync_enabled`, `vsync_enabled`, `set_render_scale`, `render_scale`, `apply`, `save`, `reset_to_defaults` | `UGameUserSettings` |
| [`ecs`](#ecs) | the whole Bevy world | `GetWorld()` |

The names before this page was grouped, and what they are now, are in
[C++](Cpp.md#old-names).

---

## me

**Syntax**
```rust
ctx.me() -> Entity
```
This actor's own object. Pass it to other functions, or store it in another
actor so it can send events back. In C++ it's the member `self`.

**Unity:** `gameObject` · **Unreal:** `this`

---

## input

### input.is_down

**Syntax**
```rust
ctx.input().is_down(key: KeyCode) -> bool
```
`true` every frame while the key is held. `false` for every key while the player
types in a text box made from code: those keys are the box's (see
[on_text_committed](#widgetson_check_changed-on_value_changed-on_text_changed-on_text_committed)),
and in the input mode `Widgets` ([set_mode](#inputset_mode)). A key held when the mode
changed or the typing ended is `false` until it's let go of and pressed again
([release_held_keys](#inputrelease_held_keys)).

**Example**
```rust
if ctx.input().is_down(KeyCode::KeyQ) {
    // lean, while Q is held
}
```

**Unity:** `Input.GetKey` · **Unreal:** `APlayerController::IsInputKeyDown`

### input.just_pressed

**Syntax**
```rust
ctx.input().just_pressed(key: KeyCode) -> bool
```
`true` only in the frame the key went down; never while the player types in a text
box, nor for the Enter or Escape that ends it, nor in the input mode `Widgets`.

**Unity:** `Input.GetKeyDown` · **Unreal:** `APlayerController::WasInputKeyJustPressed`

### input.set_mode

**Syntax**
```rust
ctx.input().set_mode(mode: InputMode)
ctx.input().mode() -> InputMode
```
Who gets the player's mouse and keys, the game or widgets:

| `InputMode` | The mouse | The keys | Unreal |
|---|---|---|---|
| `Game` (as play starts) | taken to turn the view, hidden. The game can free it and take it back ([set_mouse_captured](#inputset_mouse_captured), from keys of its own: the Apartment's Esc and a click); the engine reads no key for it | the game's | `FInputModeGameOnly` |
| `GameAndWidgets` | free, works screen widgets; doesn't turn the view; a click doesn't take it | the game's | `FInputModeGameAndUI` |
| `Widgets` | free, works screen widgets | nobody's: `is_down` and `just_pressed` say no, no input action is down, so the player doesn't walk, look or jump (a text box still takes what's typed) | `FInputModeUIOnly` |

The mouse is freed or taken from the next frame. Changing the mode lets go of the
keys held then ([release_held_keys](#inputrelease_held_keys)), so the Tab that opened
a menu or the W held while it closes doesn't go on. Play starts and stops in `Game`
with the cursor hidden. In the editor, Esc still stops Play in every mode, as Unreal's
does, and the game never sees that Esc (bind it all the same: the game built on its own
gets it); Shift+F1 frees the mouse there and a click in the view takes it back. `mode` gives the mode now (Unreal keeps it in the game viewport client, with no
getter). In C++ `input.set_mode(ps2::InputMode::Widgets)`, `input.mode()`.

**Example**: a pause menu opened with Tab and closed with its BACK button (in the
`Widgets` mode the game reads no keys, so a button closes it).
```rust
fn open(&mut self, ctx: &mut ActorContext) {
    let Some(menu) = self.menu else { return };
    ctx.widgets().set_visible(menu, true);
    ctx.input().set_mode(InputMode::Widgets);
    ctx.input().set_mouse_cursor_visible(true);
}

fn close(&mut self, ctx: &mut ActorContext, _back: Entity) {
    let Some(menu) = self.menu else { return };
    ctx.widgets().set_visible(menu, false);
    ctx.input().set_mouse_cursor_visible(false);
    ctx.input().set_mode(InputMode::Game);
}
```

**Unity:** `Cursor.lockState` with switching the Input System's action maps (or
`PlayerInput.SwitchCurrentActionMap`) · **Unreal:** `APlayerController::SetInputMode`

### input.set_mouse_cursor_visible

**Syntax**
```rust
ctx.input().set_mouse_cursor_visible(visible: bool)
ctx.input().is_mouse_cursor_visible() -> bool
```
Whether the mouse cursor shows while the mouse is free in `GameAndWidgets` or
`Widgets`; hidden, the mouse still works widgets. Off as play starts. In `Game` the
taken mouse is always hidden, and one freed with
[set_mouse_captured](#inputset_mouse_captured) always shows. In C++
`input.set_mouse_cursor_visible(true)`, `input.is_mouse_cursor_visible()`.

**Unity:** `Cursor.visible` · **Unreal:** `APlayerController::bShowMouseCursor`
(`SetShowMouseCursor`, `ShouldShowMouseCursor`)

### input.release_held_keys

**Syntax**
```rust
ctx.input().release_held_keys()
```
Every key and mouse button held now counts as up until the player lets go of it and
presses it again (the keyboard's repeat doesn't bring it back), so nothing held goes
on into what comes next. The engine does it itself when [the mode](#inputset_mode)
changes and when typing in a text box ends (the W of a name doesn't walk the player).
In C++ `input.release_held_keys()`.

**Unity:** `Input.ResetInputAxes` · **Unreal:** `APlayerController::FlushPressedKeys`

### input.set_mouse_captured

**Syntax**
```rust
ctx.input().set_mouse_captured(captured: bool)
ctx.input().is_mouse_captured() -> bool
```
Takes the mouse for the game (hidden, kept in the window, its movement the game's
[mouse axes](#input-actions-and-mapping-contexts)) or frees it (the cursor shows, the
axes are still, the keys stay the game's), at once. Only in the input mode `Game`,
where it's taken as play starts and each time the mode comes back: `GameAndWidgets`
and `Widgets` always have the mouse free, and asking does nothing there.
`is_mouse_captured` is true while the mouse is the game's. The engine frees and takes
the mouse for no key of its own: a game binds its own, so the player can get out of
the window (the Apartment's `PlayerCharacter`: Esc frees it, a click takes it back).
Asked to take it when it already has it, it takes it again (the window may have lost
it to another program). In the editor's Play, Esc is the editor's Stop and Shift+F1
frees the mouse, as in Unreal. In C++ `input.set_mouse_captured(false)`,
`input.is_mouse_captured()`.

**Example**: Esc frees the mouse, a click takes it back.
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    ctx.input().bind_key("Game", "FreeMouse", KeyCode::Escape, Vec3::X);
    ctx.input().bind_key("Game", "TakeMouse", MouseButton::Left, Vec3::X);
    ctx.input().add_context("Game", 0, true);
}

fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
    if ctx.input().action_started("FreeMouse") {
        ctx.input().set_mouse_captured(false);
    }
    if ctx.input().action_started("TakeMouse") {
        ctx.input().set_mouse_captured(true);
    }
}
```

**Unity:** `Cursor.lockState` (`CursorLockMode.Locked` / `None`) · **Unreal:**
`FViewport::CaptureMouse`, `HasMouseCapture` (the game viewport client's mouse
capture mode)

### input.keys_just_pressed

**Syntax**
```rust
ctx.input().keys_just_pressed() -> Vec<InputKey>
```
The keys and mouse buttons that went down this frame, keys first: which one the
player pressed, to rebind an action to it or for "press any key". Unlike
[just_pressed](#inputjust_pressed) and the input actions, it works in the input mode
`Widgets` too: it's what a menu reads while the game reads no keys, so the key pressed
there doesn't also do its action. Empty while a text box has the keys, and a key let
go of by [release_held_keys](#inputrelease_held_keys) doesn't come back while held.
In C++ `input.keys_just_pressed()`, their names (`"Up"`, `"MouseLeft"`).

**Example**: see [binding_value](#inputbinding_value).

**Unity:** `InputSystem.onAnyButtonPress`, `InputActionRebindingExtensions.PerformInteractiveRebinding`
· **Unreal:** a focused widget's `UUserWidget::NativeOnKeyDown` (`UInputKeySelector`),
or `UInputComponent::BindKey(EKeys::AnyKey, ...)` with the key it gives


The engine doesn't do anything with E by itself: what E does is the game's, made
from [`physics.cast_ray`](#physicscast_ray) along the
[view](#cameraview_point), tags and an [input action](#inputbind_key) (see the
example there).

### Input actions and mapping contexts

Instead of reading keys, game code can name what the player does (`"Use"`, `"Jump"`,
`"Move"`, `"Look"`), bind keys, mouse buttons and the mouse's movement to it, and read
the action. The code reading
`"Use"` stays the same when its key changes, so keys can be rebound while playing
(an options menu). Bindings live in **mapping contexts**, named sets that are turned
on and off with a priority (the game's keys; a vehicle's; a menu's over them).
Everything is made from code while playing and forgotten when play stops; the
engine binds nothing itself. Unreal: Enhanced Input (Input Actions, Input Mapping
Contexts, the Enhanced Input local player subsystem). Unity: the Input System's
actions and action maps.

A key is an `InputKey`: a `KeyCode`, a `MouseButton` or a `MouseAxis`
(`KeyCode::KeyE.into()`; the functions take any). In C++ a key is its name, as for
[is_down](#inputis_down), plus `"MouseLeft"`, `"MouseRight"`, `"MouseMiddle"`,
`"MouseBack"`, `"MouseForward"`, `"MouseX"`, `"MouseY"`, `"MouseXY"`, and
`"RightShift"`, `"RightCtrl"`, `"RightAlt"`, and any other key by Bevy's `KeyCode`
name (`"Comma"`, `"Delete"`, `"PageUp"`, `"Numpad1"`, `"F13"`), mouse buttons past
the five as `"MouseOther6"`; `InputKey::from_name` and `name()` go between the two in
Rust, and every name `name()` gives is read back (only a key Bevy doesn't know,
`KeyCode::Unidentified`, has none).

A **mouse axis** is how far the mouse moved this frame, in pixels, **up and right
+** (as Unreal's; the screen's y goes the other way): `MouseAxis::X` (`"MouseX"`)
across, `MouseAxis::Y` (`"MouseY"`) up and down, `MouseAxis::XY` (`"MouseXY"`)
both. It isn't held like a key: every frame the mouse moves it gives its action
that much (times the binding's `value`, see [bind_key](#inputbind_key)), and
nothing while it's still. The engine doesn't turn the view with the mouse itself:
a game binds an action such as `"Look"` to `MouseXY` and turns the view with
[`motion.add_yaw_input` / `add_pitch_input`](#motionadd_yaw_input-add_pitch_input).
The axes are zero while the mouse isn't the game's: freed
([set_mouse_captured](#inputset_mouse_captured)), in the input
modes `GameAndWidgets` and `Widgets` (the cursor works widgets), and while a text
box has the keys. Unreal: the keys `Mouse X`, `Mouse Y` and `Mouse XY 2D-Axis`
(`EKeys::MouseX`, `MouseY`, `Mouse2D`).

### input.bind_key

**Syntax**
```rust
ctx.input().bind_key(context: &str, action: &str, key: impl Into<InputKey>, value: Vec3)
ctx.input().unbind_key(context: &str, action: &str, key: impl Into<InputKey>) -> bool
ctx.input().unbind_action(context: &str, action: &str)
```
`bind_key` binds `key` to `action` in the mapping context `context` (made if it isn't
there yet). While the key is held, the action's value gets `value` added: `Vec3::X`
for a plain button, a direction for movement keys (W `-Z`, S `Z`, A `-X`, D `X`).
A [mouse axis](#input-actions-and-mapping-contexts) gives `value` times how far it
moved; `MouseXY` gives its x times `value.x` and its y times `value.y`, so bind it
with both (`Vec3::new(0.0025, 0.0025, 0.0)`: a sensitivity, Unreal's Scalar
modifier; a negative y inverts it, Negate).
Several keys of one action add up (Unreal's default for one action held through
several keys takes the biggest instead). Bound again, the key's value changes. Nothing
happens until the context is on ([add_context](#inputadd_context)).

`unbind_key` takes the key off the action (false if it wasn't bound there);
`unbind_action` takes all of its keys off. Rebinding while playing is `unbind_key`
then `bind_key`; an action held while its key is taken away goes up
([action_completed](#inputaction_value)).

In C++ `input.bind_key("Game", "Use", "E")` (the value is `{1, 0, 0}` if left out,
which for `"MouseXY"` keeps only its x; false for a key name it doesn't know), `input.unbind_key(context, action, key)`,
`input.unbind_action(context, action)`.

**Example**: the keys of a game's own context, turned on as play starts.
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    ctx.input().bind_key("Game", "Use", KeyCode::KeyE, Vec3::X);
    ctx.input().bind_key("Game", "Move", KeyCode::KeyW, Vec3::NEG_Z);
    ctx.input().bind_key("Game", "Move", KeyCode::KeyS, Vec3::Z);
    ctx.input().add_context("Game", 0, true);
}
```

**Unity:** `InputAction.AddBinding`, `ApplyBindingOverride` · **Unreal:**
`UInputMappingContext::MapKey` (with Negate, Swizzle and Scalar modifiers for
`value`), `UnmapKey`, `UnmapAllKeysFromAction`

### input.add_context

**Syntax**
```rust
ctx.input().add_context(context: &str, priority: i32, ignore_held_keys: bool)
ctx.input().remove_context(context: &str)
ctx.input().has_context(context: &str) -> bool
```
Turns a mapping context on with a priority, or off (its bindings stay for when it's
on again). A key bound in a context that's on belongs to it and to others of the
same priority, not to lower ones: a menu's context at priority 1 binding E takes E
from the game's at 0, while the game's other keys go on working. Already on, the
priority changes.

A key that's held as a binding of it begins to count (its context turned on, a key
bound in a context that's on, a key taken from or given back to another context as
one goes on or off) does nothing there until it's let go of and pressed again: E
that gets into a car whose context binds E to "Exit" doesn't get out again at once,
and the Tab that opened a menu doesn't close it through the menu's Tab. Unreal does
the same unless told otherwise. `ignore_held_keys` `false` lets the keys held as
this context goes on count in it at once (for a context whose actions should carry
on, say a run held while a vehicle's context goes on). Turning a context off always
waits for held keys.

In C++ `input.add_context("Game")` (priority 0 and `ignore_held_keys` `true` if
left out), `input.remove_context(context)`, `input.has_context(context)`.

**Unity:** `InputActionMap.Enable` / `Disable` · **Unreal:**
`UEnhancedInputLocalPlayerSubsystem::AddMappingContext` (with
`FModifyContextOptions::bIgnoreAllPressedKeysUntilRelease`), `RemoveMappingContext`,
`HasMappingContext`

### input.action_value

**Syntax**
```rust
ctx.input().action_value(action: &str) -> Vec3
ctx.input().is_action_down(action: &str) -> bool
ctx.input().action_started(action: &str) -> bool
ctx.input().action_completed(action: &str) -> bool
```
What the action does this frame, worked out as the frame starts from the keys held
in the contexts that are on:

- `action_value`: the values of its held keys added up; zero if none is held.
- `is_action_down`: every frame its value isn't zero (W and S held together cancel
  out: not down).
- `action_started`: only in the frame it went down.
- `action_completed`: only in the frame it went up: its keys let go of, taken off
  it, its context turned off, or the keys let go of by a [mode change](#inputset_mode)
  or [release_held_keys](#inputrelease_held_keys).

An action nothing is bound to is zero and `false`. Like [is_down](#inputis_down),
the first three are zero and `false` while a text box has the keys and in the input
mode `Widgets`; `action_completed` comes through always. In C++ the same names;
`action_value` gives a `ps2::Vec3`.

**Example**
```rust
fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
    if ctx.input().action_started("Use") {
        // what Use does, once per press
    }
    let walk = ctx.input().action_value("Move");
    if walk != Vec3::ZERO {
        ctx.motion().add_input(walk, 1.0);
    }
}
```

**Unity:** `InputAction.ReadValue`, `IsPressed`, `WasPressedThisFrame`,
`WasReleasedThisFrame` · **Unreal:** `UEnhancedPlayerInput::GetActionValue`
(`FInputActionValue`), and `ETriggerEvent::Triggered`, `Started`, `Completed` (what
`UEnhancedInputComponent::BindAction` calls on)

### input.keys_for_action

**Syntax**
```rust
ctx.input().keys_for_action(action: &str) -> Vec<InputKey>
```
The keys bound to the action in the contexts that are on (leaving out those a
context of higher priority takes), highest priority first; empty if there are none.
For showing the player which key does it: `keys[0].name()` is `"E"`, `"Space"`,
`"MouseLeft"`. In C++ `input.keys_for_action("Use")` gives a
`std::vector<std::string>` of the names.

**Example**: a prompt that follows a rebinding.
```rust
let prompt = match ctx.input().keys_for_action("Use").first() {
    Some(key) => format!("[{}] Open", key.name()),
    None => "Open".to_string(),
};
```

**Unity:** `InputAction.GetBindingDisplayString` · **Unreal:**
`UEnhancedInputLocalPlayerSubsystem::QueryKeysMappedToAction`

### input.binding_value

**Syntax**
```rust
ctx.input().binding_value(context: &str, action: &str, key: impl Into<InputKey>) -> Option<Vec3>
```
What `key` gives `action` in `context` while held: the `value` it was bound with
([bind_key](#inputbind_key)); `None` if it isn't bound there. Rebinding one key of an
action whose keys give different values (the four of `"Move"`) is finding it by its
value, then `unbind_key` and `bind_key` the new one with the same value. In C++
`input.binding_value(context, action, key)`, a `std::optional<ps2::Vec3>`.

**Example**: the next key pressed walks ahead instead of the one that did; Escape
cancels.
```rust
if self.listening {
    let pressed = ctx.input().keys_just_pressed();
    if let Some(&new) = pressed.first() {
        self.listening = false;
        if new != KeyCode::Escape.into() {
            let keys = ctx.input().keys_for_action("Move");
            for old in keys {
                if ctx.input().binding_value("Game", "Move", old) == Some(Vec3::NEG_Z) {
                    ctx.input().unbind_key("Game", "Move", old);
                }
            }
            ctx.input().bind_key("Game", "Move", new, Vec3::NEG_Z);
        }
    }
}
```
Keys rebound this way last until play stops: saving them for the player between runs
waits for saved settings (roadmap, Game state and saving).

**Unity:** `InputAction.bindings` (an `InputBinding`'s path and processors) · **Unreal:**
the modifiers of a key's `FEnhancedActionKeyMapping` (`UInputMappingContext::GetMappings`)

---

## events

### events.send

**Syntax**
```rust
ctx.events().send(to: Entity, name: &str)
```
Calls [`on_event`](Actor.md#on_event) of another actor next frame, with this
actor as `from`. Placed sounds understand `play` and `stop`; see each class for
its events.

**Example**
```rust
if let Some(door) = ctx.world().find(&self.door) {
    ctx.events().send(door, "open");
}
```

**Unity:** `SendMessage` · **Unreal:** none as one function: calling an interface
or a custom event

---

## sound

### sound.play

**Syntax**
```rust
ctx.sound().play(sound: &str) -> Option<Entity>
```
Plays a sound once at this actor, following it. `sound` is a file in `assets/`
or a folder (then a random file from it). Make it a field with `sound` in its
name, so it's chosen in Details. Gives back the voice, for `fade_out`; nothing
plays if `sound` is empty.

**Example**
```rust
/// Sound file or folder.
knock_sound: String,
// …
ctx.sound().play(&self.knock_sound);
```

**Unity:** `AudioSource.PlayOneShot` · **Unreal:** `UGameplayStatics::SpawnSoundAttached`

### sound.play_with

**Syntax**
```rust
ctx.sound().play_with(sound: SoundSource, place: SoundPlace) -> Option<Entity>
```
Plays a sound with your own settings (volume, pitch, falloff…), anywhere. See
[Sound](Sound.md). Not in C++ yet.

**Example**
```rust
let mut sound = SoundSource::once(&self.whisper);
sound.volume = 0.5;
ctx.sound().play_with(sound, SoundPlace::Everywhere);
```

**Unreal:** `UGameplayStatics::SpawnSoundAtLocation` with its volume and attenuation

### sound.start

**Syntax**
```rust
ctx.sound().start(object: Entity)
```
Starts a sound object placed in the level, such as one with **Starts with the
game** turned off.

**Example**
```rust
if let Some(radio) = ctx.world().find(&self.radio) {
    ctx.sound().start(radio);
}
```

**Unity:** `AudioSource.Play` · **Unreal:** `UAudioComponent::Play`

### sound.fade_out

**Syntax**
```rust
ctx.sound().fade_out(what: Entity, seconds: f32)
```
Fades out over `seconds`: a voice from `play`, or everything playing from an
object.

**Unity:** `AudioSource.Stop` · **Unreal:** `UAudioComponent::FadeOut`

---

## widgets

Game code builds its interface element by element, like building UMG widgets in
Unreal C++: a **root** over the player's view ([`create_on_screen`](#widgetscreate_on_screen)),
on a Panel in the level ([`create_on_panel`](#widgetscreate_on_panel)) or over a
placed camera's picture ([`create_on_camera`](#widgetscreate_on_camera)), elements
added to it and to each other ([`add`](#widgetsadd)), then changed while
playing. Every element is an entity, its **handle**: keep the ones you change in
your class. Sizes and positions are in **design pixels**, pixels of a 480-line
picture, so a widget keeps its share of the screen at any resolution. They're
drawn at the screen's own size, sharp, whatever the render scale
(`settings.set_render_scale` makes only the 3D picture's pixels big), as Unreal
draws UMG whatever `r.ScreenPercentage` is; the mouse is read in the screen's
pixels. On a panel, sizes are the panel's own pixels instead. A panel's buttons
are pressed by a pointer the game aims and presses ([`aim_pointer`](#widgetsaim_pointer)),
with whatever key it chooses. Everything made goes when Play stops.

| Function | Does | Unreal |
|---|---|---|
| `create_on_screen(z_order)` | a root over the player's view | `CreateWidget` + `AddToViewport` |
| `create_on_panel(panel)` | a root on a Panel in the level | `UWidgetComponent::SetWidget`, World space |
| `create_on_camera(camera)` | a root over a placed camera's picture | a widget drawn into a render target |
| `aim_pointer(start, end, ignore)`, `press_pointer()`, `release_pointer()` | a pointer for panels: aimed along a line, pressed like the mouse button | `UWidgetInteractionComponent`, `PressPointerKey`, `ReleasePointerKey` |
| `add(parent, WidgetType, name)` | a new element in another | `ConstructWidget` + `AddChild` |
| `remove(element)` | takes it away, with what's in it | `RemoveFromParent` |
| `find(under, name)` | an element by its name | `GetWidgetFromName` |
| `set_text`, `set_font`, `set_shadow` | what a text says and how | `UTextBlock::SetText`, `SetFont`, `SetShadowOffset` |
| `set_visible`, `set_colour`, `set_image`, `set_progress` | show, colour, picture, bar | `SetVisibility`, `SetColorAndOpacity`, `SetBrushFromTexture`, `SetPercent` |
| `set_anchor`, `set_position`, `set_size` | where it is in a canvas, its size | `UCanvasPanelSlot::SetAnchors`, `SetPosition`, `SetSize` |
| `set_alignment`, `set_padding`, `set_gap`, `set_columns` | where it sits in a box, room around and between | slot alignment, `SetPadding` |
| `set_outline`, `set_edge`, `set_corners`, `set_button_colours` | a text's outline, a box's edge and corners, a button's colours | `FFontOutlineSettings`, the brush's `OutlineSettings`, `UButton::SetStyle` |
| `on_clicked(button, function)` | a function called on each click | `UButton::OnClicked` |
| `set_checked`, `set_value`, `set_range`, `set_hint`, `set_max_length`; `is_checked`, `value`, `text` | a check box, slider or text box, set and read | `UCheckBox::SetIsChecked`, `USlider::SetValue`, `UEditableTextBox::SetHintText`, `GetText` |
| `on_check_changed`, `on_value_changed`, `on_text_changed`, `on_text_committed` | a function called when the player changes one | `OnCheckStateChanged`, `OnValueChanged`, `OnTextChanged`, `OnTextCommitted` |
| `set_opacity`, `set_translation` | how solid, moved from its place, changed where it's drawn | `SetRenderOpacity`, `SetRenderTranslation` |
| `play_blink`, `play_fade`, `play_move`, `stop_animations`, `is_animating` | blinking, fading and moving over time | `PlayAnimation`, `StopAllAnimations`, `IsAnyAnimationPlaying` |

**Example**: the crosshair and "[E] Open" of the Apartment's `Hands` class, in Rust:
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    let root = ctx.widgets().create_on_screen(0);
    if let Some(crosshair) = ctx.widgets().add(root, WidgetType::Image, "Crosshair") {
        ctx.widgets().set_anchor(crosshair, Anchor::Centre);
        ctx.widgets().set_size(crosshair, 3.0, 3.0);
        ctx.widgets().set_colour(crosshair, Color::srgba(0.92, 0.92, 0.88, 0.6));
    }
    self.prompt = ctx.widgets().add(root, WidgetType::Text, "Prompt");
    if let Some(prompt) = self.prompt {
        ctx.widgets().set_anchor(prompt, Anchor::Centre);
        ctx.widgets().set_position(prompt, 0.0, 56.0);
        ctx.widgets().set_font(prompt, "", 22.0);
        ctx.widgets().set_shadow(prompt, 2.0, 2.0, Color::srgba(0.0, 0.0, 0.0, 0.8));
    }
}

fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
    if let Some(prompt) = self.prompt {
        ctx.widgets().set_text(prompt, "[E] Open");
    }
}
```

### WidgetType

**Syntax**
```rust
pub enum WidgetType {
    Canvas, Row, Column, Overlay, Grid, ScrollBox, Text, Image, Box, Button, ProgressBar, Spacer,
    CheckBox, Slider, TextBox,
}
```
What [`add`](#widgetsadd) makes. Panels hold others: **Canvas** places each by its
anchor and position; **Row** side by side, **Column** one under the other (with
[`set_gap`](#widgetsset_gap) between); **Overlay** on top of each other, the last on
top; **Grid** in rows of [`set_columns`](#widgetsset_columns) cells; **ScrollBox** a
column the mouse wheel scrolls. **Text** is writing (16 pixels high, white, until
changed) and holds nothing. **Image** is a picture from `assets/`, or a plain block of
its colour (white). **Box** is a background (black, 60%) behind what it holds,
**Button** a box the mouse clicks, **ProgressBar** a bar filled from the left,
**Spacer** empty room of its size. The controls hold nothing: **CheckBox** a box
ticked and unticked by clicking it (16 pixels, unticked), **Slider** a handle dragged
along a bar (100 by 12 pixels, 0 to 1), **TextBox** a line the player types in after
clicking it, Enter sends it (120 pixels wide); see [set_checked](#widgetsset_checked-is_checked).
A new element sits at the top left of a canvas, or
at the start of a row or column, and is as big as what it holds. In C++
`ps2::WidgetType`; in C `PS2_WIDGET_*`.

**Unity:** UI Toolkit's `VisualElement`, `Label`, `Image`, `Button`, `ScrollView` ·
**Unreal:** `UCanvasPanel`, `UHorizontalBox`, `UVerticalBox`, `UOverlay`,
`UUniformGridPanel`, `UScrollBox`, `UTextBlock`, `UImage`, `UBorder`, `UButton`,
`UProgressBar`, `USpacer`, `UCheckBox`, `USlider`, `UEditableTextBox`

### widgets.create_on_screen

**Syntax**
```rust
ctx.widgets().create_on_screen(z_order: i32) -> Entity
```
A new, empty root over the player's view, filling it: a canvas to
[`add`](#widgetsadd) elements to. Roots with a higher `z_order` are in front. It
shows as soon as there's a player view, so it can be made in `on_begin`, and goes
with [`remove`](#widgetsremove) or when Play stops (not when the actor that made it
goes, as in Unreal). It's drawn at the screen's own size, sharp, whatever the render
scale.

**Unity:** a `UIDocument`'s root `VisualElement` (`sortingOrder`) · **Unreal:**
`CreateWidget` + `UUserWidget::AddToViewport(ZOrder)`

### widgets.create_on_panel

**Syntax**
```rust
ctx.widgets().create_on_panel(panel: Entity) -> Option<Entity>
```
A new, empty root on a **Panel** placed in the level (`panel` is its object: **Add >
Things > Panel**, see [Widget](Widget.md#the-panel-placed-in-the-level)), filling its picture: a
sign, a computer screen, a keypad on a wall. Sizes and positions in it are the
panel's own pixels, its **Sharpness** lines high (240 unless changed), as Unreal lays
a widget component out at its draw size: a 16-pixel text on a 240-line panel is a
fifteenth of its height. Parts left clear are see-through; **Glows** decides whether
the room's lights light it. It shows as soon as the panel does, is drawn on the new
picture if the panel's settings change, and goes with the panel, with
[`remove`](#widgetsremove) or when Play stops. None (and a warning) if `panel` isn't
a Panel. Its buttons are pressed with [`aim_pointer`](#widgetsaim_pointer).

Made from code, it's made when the class begins, so in the editor the panel is blank
until Play, like a widget built in C++ in Unreal's `BeginPlay` (a construction event
that also runs while editing is on the roadmap).

**Example**: a class on the panel itself fills it.
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    let me = ctx.me();
    let Some(root) = ctx.widgets().create_on_panel(me) else { return };
    if let Some(sign) = ctx.widgets().add(root, WidgetType::Text, "Sign") {
        ctx.widgets().set_anchor(sign, Anchor::Centre);
        ctx.widgets().set_text(sign, "EXIT");
    }
}
```

**Unity:** a World Space `Canvas` (or a `UIDocument` on a `PanelSettings` render
texture) · **Unreal:** `UWidgetComponent::SetWidget` on a widget component in World
space

### widgets.create_on_camera

**Syntax**
```rust
ctx.widgets().create_on_camera(camera: Entity) -> Option<Entity>
```
A new, empty root over the picture of a **Security Camera** placed in the level
(`camera` is its object), so it shows on every TV tuned to that camera: a label, a
clock, a REC dot. Sizes are design pixels of a 480-line picture, as on the screen,
so a camera's small picture (144 lines at the normal sharpness) shows them at
less than a third. They're drawn on top of its VHS look, if it has one, clean. It goes with the
camera, with [`remove`](#widgetsremove) or when Play stops. None (and a warning) if
`camera` isn't a placed camera. Like a panel's, it's made when the class begins: the
camera's TVs show it only in Play.

**Example**
```rust
let camera = ctx.world().find("Hall Camera")?;
let root = ctx.widgets().create_on_camera(camera)?;
let label = ctx.widgets().add(root, WidgetType::Text, "Label")?;
ctx.widgets().set_text(label, "CAM 2");
ctx.widgets().set_font(label, "", 40.0);
```

**Unity:** a Screen Space - Camera canvas on a camera that renders to a
`RenderTexture` · **Unreal:** no one function: a widget drawn into a
`USceneCaptureComponent2D`'s render target (`FWidgetRenderer::DrawWidget`)

### widgets.aim_pointer

**Syntax**
```rust
ctx.widgets().aim_pointer(start: Vec3, end: Vec3, ignore: &[Entity]) -> Option<Entity>
ctx.widgets().press_pointer()
ctx.widgets().release_pointer()
```
A pointer for the widgets on panels in the level, like a mouse the game moves.
`aim_pointer` points it along the line from `start` to `end` (what the player looks
at: from [`camera.view_point`](#cameraview_point) along its `forward()`, as far as
they reach) **for this frame**, so call it every tick it should stay there; it gives
the Panel it's on, the first one on the line, or none. Something solid in front of a
panel hides it (the wall it hangs on doesn't); this actor's object and those in
`ignore` are left out. While it's on a panel, the controls under it light up as
under the mouse.

`press_pointer` puts its button down and `release_pointer` lets it go, like the
mouse's left button: a button it went down on and is still on when let go is
clicked, and its [`on_clicked`](#widgetson_clicked) function called.
They take effect from the next frame. Which key presses it is the game's: the
engine has no "use" key. Aimed nowhere, the pointer leaves the panel it was on,
letting go there. There is one such pointer; while it's on a panel the mouse doesn't
work widgets.

**Example**: the Apartment's `Hands` presses panels with E (in C++).
```rust
fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
    if self.pressing && !ctx.input().is_down(KeyCode::KeyE) {
        ctx.widgets().release_pointer();
        self.pressing = false;
    }
    let view = ctx.camera().view_point();
    let player = ctx.world().player_pawn();
    let ignore: Vec<Entity> = player.into_iter().collect();
    let end = view.translation + view.forward() * 2.5;
    if ctx.widgets().aim_pointer(view.translation, end, &ignore).is_some()
        && ctx.input().just_pressed(KeyCode::KeyE)
    {
        ctx.widgets().press_pointer();
        self.pressing = true;
    }
}
```

**Unity:** a world-space canvas's `GraphicRaycaster` with a custom pointer (as the
XR Interaction Toolkit's ray interactor), `ExecuteEvents` pointer down and up ·
**Unreal:** `UWidgetInteractionComponent` (its trace, `GetHoveredWidgetComponent`),
`PressPointerKey(EKeys::LeftMouseButton)`, `ReleasePointerKey`

### widgets.add

**Syntax**
```rust
ctx.widgets().add(parent: Entity, kind: WidgetType, name: &str) -> Option<Entity>
```
A new element of [type](#widgettype) `kind` in `parent` (a root or another element),
after those already there, and its handle. `name` is for [`find`](#widgetsfind) and
shows in the log. None if `parent` isn't an element made from code or holds nothing
(a text). A button's words are a text added to the button.

**Example**
```rust
let menu = ctx.widgets().add(root, WidgetType::Column, "Menu")?;
let ok = ctx.widgets().add(menu, WidgetType::Button, "Ok")?;
let words = ctx.widgets().add(ok, WidgetType::Text, "OkWords")?;
ctx.widgets().set_text(words, "OK");
```

**Unity:** `new Button()` + `parent.Add(child)` · **Unreal:**
`UWidgetTree::ConstructWidget` + `UPanelWidget::AddChild`

### widgets.remove

**Syntax**
```rust
ctx.widgets().remove(element: Entity)
```
Takes an element away with everything in it; a root leaves the screen. Their
buttons call nothing more. Nothing if it's gone.

**Unity:** `VisualElement.RemoveFromHierarchy` · **Unreal:** `UWidget::RemoveFromParent`

### widgets.find

**Syntax**
```rust
ctx.widgets().find(under: Entity, name: &str) -> Option<Entity>
```
The first element called `name`: `under` itself or one in it, parents before their
children. Keeping the handles from `add` is quicker.

**Unity:** `root.Q<Label>("Clock")` · **Unreal:** `UUserWidget::GetWidgetFromName`

### widgets.set_text

**Syntax**
```rust
ctx.widgets().set_text(element: Entity, text: &str)
```
What a text or text box says (a text box's without calling its
[`on_text_changed`](#widgetson_check_changed-on_value_changed-on_text_changed-on_text_committed)
function). Changed where it's drawn, so calling it every frame costs little, and
nothing at all when the text is the same.

**Unity:** `label.text = ...` · **Unreal:** `UTextBlock::SetText`

### widgets.set_font

**Syntax**
```rust
ctx.widgets().set_font(element: Entity, font: &str, size: f32)
```
A text's or text box's font, a `.ttf` or `.otf` file in `assets/` such as a pixel font (`""` for
the engine's own), and its height in design pixels (0 keeps the height it has).
Letters are drawn without smoothing, as the PS2 did.

**Unity:** `style.unityFont`, `style.fontSize` · **Unreal:** `UTextBlock::SetFont`
(`FSlateFontInfo`: font and size)

### widgets.set_shadow

**Syntax**
```rust
ctx.widgets().set_shadow(element: Entity, x: f32, y: f32, colour: Color)
```
A copy of a text behind it, moved `x` design pixels right and `y` down, in
`colour`. A colour with alpha 0 takes it away. (C++ gives it 80% black by default.)

**Unity:** `style.textShadow` · **Unreal:** `UTextBlock::SetShadowOffset` +
`SetShadowColorAndOpacity`

### widgets.set_visible

**Syntax**
```rust
ctx.widgets().set_visible(element: Entity, visible: bool)
```
Shows or hides an element and everything in it. Hidden, it keeps its room in a row
or column. Changed where it's drawn, like `set_text`.

**Unity:** `style.visibility` · **Unreal:** `UWidget::SetVisibility` (`Visible` / `Hidden`)

### widgets.set_colour

**Syntax**
```rust
ctx.widgets().set_colour(element: Entity, colour: Color)
```
A text's colour, an image's tint (or its colour, without a picture), a box's
background, a progress bar's fill, a button's colour when the mouse isn't on it
(all three with [`set_button_colours`](#widgetsset_button_colours)), a check box's
tick, a slider's bar up to its handle, a text box's writing. Alpha makes it
see-through. Nothing for panels.

**Unity:** `style.color`, `style.backgroundColor`, `style.unityBackgroundImageTintColor`
· **Unreal:** `UTextBlock::SetColorAndOpacity`, `UImage::SetColorAndOpacity`,
`UBorder::SetBrushColor`, `UProgressBar::SetFillColorAndOpacity`,
`UButton::SetBackgroundColor`

### widgets.set_image

**Syntax**
```rust
ctx.widgets().set_image(element: Entity, image: &str)
```
An image's picture, a file in `assets/` (`.png`...), stretched over the image's
size; `""` for a plain block of its colour. Best keep the path in a field of the
class, so it's chosen in the editor.

**Unity:** `style.backgroundImage` · **Unreal:** `UImage::SetBrushFromTexture`

### widgets.set_progress

**Syntax**
```rust
ctx.widgets().set_progress(element: Entity, value: f32)
```
How full a progress bar is, 0 (empty) to 1 (full). Changed where it's drawn.

**Unity:** `ProgressBar.value` · **Unreal:** `UProgressBar::SetPercent`

### widgets.set_anchor

**Syntax**
```rust
ctx.widgets().set_anchor(element: Entity, anchor: Anchor)
// Anchor: TopLeft, Top, TopRight, Left, Centre, Right, BottomLeft, Bottom, BottomRight, Stretch
```
In a canvas (a root is one): the point of the canvas it's placed from, and the
element's own matching point goes there, so `Centre` really centres it and
`BottomRight` puts its bottom right corner in the canvas's. `Stretch` covers the
whole canvas. Elsewhere it does nothing.

**Unity:** `style.position = Absolute` with `left` / `right` / `top` / `bottom` ·
**Unreal:** `UCanvasPanelSlot::SetAnchors` with `SetAlignment` at the same point
(the anchor presets)

### widgets.set_position

**Syntax**
```rust
ctx.widgets().set_position(element: Entity, x: f32, y: f32)
```
In a canvas: moved from its anchor, `x` design pixels to the right and `y` down (on
a panel, the panel's own pixels).

**Unity:** `style.left`, `style.top` · **Unreal:** `UCanvasPanelSlot::SetPosition`

### widgets.set_size

**Syntax**
```rust
ctx.widgets().set_size(element: Entity, width: f32, height: f32)
```
Its size in design pixels; 0 (or less) for as big as what it holds, each way (the
default).

**Unity:** `style.width`, `style.height` · **Unreal:** `UCanvasPanelSlot::SetSize`,
`SetAutoSize`; `USizeBox`

### widgets.set_alignment

**Syntax**
```rust
ctx.widgets().set_alignment(element: Entity, across: Align, down: Align)
// Align: Start, Centre, End, Fill
```
Where it sits in the room a row, column, overlay, grid cell, box or button gives it,
across and down. `Fill` takes all the room; along a row or column, the room left is
shared between those that fill.

**Unity:** `style.alignSelf`, `style.flexGrow` · **Unreal:** a slot's
`SetHorizontalAlignment` / `SetVerticalAlignment`, and `SetSize(Fill)` in a box

### widgets.set_padding

**Syntax**
```rust
ctx.widgets().set_padding(element: Entity, left: f32, top: f32, right: f32, bottom: f32)
```
Room inside its edges, around what it holds, in design pixels: a button's words
away from its edge.

**Unity:** `style.paddingLeft`... · **Unreal:** `UBorder::SetPadding`, `UButton`'s
padding

### widgets.set_gap

**Syntax**
```rust
ctx.widgets().set_gap(element: Entity, across: f32, down: f32)
```
Room between the elements of a row (`across`), a column or scroll box (`down`), or a
grid (both), in design pixels.

**Unity:** `style.marginRight` on each · **Unreal:** none (each slot's padding)

### widgets.set_columns

**Syntax**
```rust
ctx.widgets().set_columns(element: Entity, columns: u32)
```
How many cells a grid's rows have (at least 1; 2 when it's made). Its elements fill
them in the order they were added, a row at a time: a keypad's keys.

**Unity:** none (`flexWrap`) · **Unreal:** `UUniformGridPanel`, each slot's row and column

### widgets.on_clicked

**Syntax**
```rust
ctx.widgets().on_clicked(button: Entity, function: ClickFunction<Self>)
// fn pressed(&mut self, ctx: &mut ActorContext, button: Entity)
```
Calls `function` of this actor each time `button` is clicked (pressed and let go on
it with the mouse, or on a panel with [`press_pointer`](#widgetsaim_pointer)), with the button, so one function can serve many. One function
per button and actor: calling it again replaces it. Until the button is removed,
the actor goes or Play stops. In C++ it's any function, such as a lambda:
`widgets.on_clicked(ok, [this] { close(); })`; an empty one,
`widgets.on_clicked(ok, {})`, stops it (Unreal: `OnClicked.Clear`).

**Example**
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    let root = ctx.widgets().create_on_screen(1);
    if let Some(ok) = ctx.widgets().add(root, WidgetType::Button, "Ok") {
        ctx.widgets().on_clicked(ok, Self::pressed);
    }
}

fn pressed(&mut self, ctx: &mut ActorContext, button: Entity) {
    ctx.widgets().remove(button);
}
```

**Unity:** `button.clicked += ...` · **Unreal:** `UButton::OnClicked.AddDynamic`

### widgets.set_outline

**Syntax**
```rust
ctx.widgets().set_outline(text: Entity, size: f32, colour: Color)
```
An edge around a text's letters, `size` design pixels thick (at least one pixel of
the picture), in `colour`, drawn as copies of the text behind it. A size of 0 or a
colour with alpha 0 takes it away. Reads on any background, as a camcorder's writing
does. (C++ gives it one pixel of black by default.)

**Example**
```rust
ctx.widgets().set_outline(clock, 1.0, Color::BLACK);
```

**Unity:** `style.unityTextOutlineWidth`, `unityTextOutlineColor` · **Unreal:**
`FSlateFontInfo::OutlineSettings` (`OutlineSize`, `OutlineColor`), given with
`UTextBlock::SetFont`

### widgets.set_edge, set_corners

**Syntax**
```rust
ctx.widgets().set_edge(element: Entity, width: f32, colour: Color)
ctx.widgets().set_corners(element: Entity, radius: f32)
```
`set_edge`: the edge of a box, button, check box or text box, `width` design pixels
(0 for none) in `colour`. `set_corners`: round corners on a box or button, of this
radius in design pixels (0 for square: a circle is a square box with corners half
its side).

**Example**
```rust
ctx.widgets().set_edge(frame, 2.0, Color::srgb(0.95, 0.95, 0.9));
ctx.widgets().set_corners(frame, 4.0);
```

**Unity:** `style.borderWidth`, `borderColor`, `borderRadius` · **Unreal:** the
brush's `OutlineSettings` (`Width`, `Color`, `CornerRadii`), `UBorder::SetBrush`

### widgets.set_button_colours

**Syntax**
```rust
ctx.widgets().set_button_colours(button: Entity, normal: Color, hovered: Color, pressed: Color)
```
A button's colour as it is, with the mouse (or a panel's pointer) on it, and held
down on it. At first dark grey, lighter, darker.

**Example**
```rust
let (normal, hovered, pressed) = (Color::srgb(0.18, 0.2, 0.18), Color::srgb(0.3, 0.34, 0.3), Color::srgb(0.1, 0.1, 0.1));
ctx.widgets().set_button_colours(key, normal, hovered, pressed);
```

**Unity:** `:hover` and `:active` styles · **Unreal:** `UButton::SetStyle`
(`FButtonStyle` `Normal`, `Hovered`, `Pressed`)

### widgets.set_checked, is_checked

**Syntax**
```rust
ctx.widgets().set_checked(check_box: Entity, checked: bool)
ctx.widgets().is_checked(check_box: Entity) -> bool
```
Ticks or unticks a check box, and whether it's ticked now (false for anything else).
Setting it from code doesn't call its
[`on_check_changed`](#widgetson_check_changed-on_value_changed-on_text_changed-on_text_committed)
function. Changed where it's drawn.

**Unity:** `Toggle.value` · **Unreal:** `UCheckBox::SetIsChecked`, `IsChecked`

### widgets.is_hovered

**Syntax**
```rust
ctx.widgets().is_hovered(element: Entity) -> bool
```
Whether the mouse is over the element now: over the box it's drawn in, shown, on the
picture its widget is on. Any element (a button, a box, a text), so a panel is
hovered while the mouse is on a button in it. Unlike Unreal, an element covered by
another one drawn over it still counts as hovered (only its box is looked at). False
while it isn't drawn, while the mouse is on no picture, and while the game has the
mouse (`InputMode::Game` with the mouse captured, see
[set_mouse_captured](#inputset_mouse_captured)): nothing hovers then, as in Unreal
while the viewport captures the mouse. The world pointer aimed at a panel
([aim_pointer](#widgetsaim_pointer)) makes that
panel's elements hovered where it points, also while the game has the mouse, as Unreal's
`UWidgetInteractionComponent` does. To tell a click on a menu from one outside it.
In C++ `widgets.is_hovered(e)`.

**Example**: a click outside the menu closes it.
```rust
if ctx.input().keys_just_pressed().first() == Some(&MouseButton::Left.into())
    && !ctx.widgets().is_hovered(self.menu)
{
    ctx.widgets().set_visible(self.menu, false);
}
```

**Unity:** `VisualElement` `PointerEnterEvent` / `PointerLeaveEvent`, `EventSystem.IsPointerOverGameObject`
· **Unreal:** `UWidget::IsHovered`

### widgets.set_value, value, set_range

**Syntax**
```rust
ctx.widgets().set_value(slider: Entity, value: f32)
ctx.widgets().value(element: Entity) -> f32
ctx.widgets().set_range(slider: Entity, min: f32, max: f32, step: f32)
```
A slider's value, kept between its smallest and largest and on a step; what it is
now (or how full a progress bar is; 0 for anything else). `set_range` gives its
smallest and largest value and the step it moves in (0 for any value); at first 0
to 1, any value, and takes the value into it. NaN or infinity is refused (with a
warning; the range stays). Setting it from code doesn't call its `on_value_changed`
function.

**Unity:** `Slider.value`, `lowValue`, `highValue` · **Unreal:** `USlider::SetValue`,
`GetValue`, `SetMinValue`, `SetMaxValue`, `SetStepSize`

### widgets.set_hint, set_max_length, text

**Syntax**
```rust
ctx.widgets().set_hint(text_box: Entity, hint: &str)
ctx.widgets().set_max_length(text_box: Entity, letters: u32)
ctx.widgets().text(element: Entity) -> String
```
A text box's hint, shown dimmed while it's empty; the most letters the player can
type, and `set_text` can put in (what's in it already is cut to it; 0 for no
limit); what a text or text box says now (what the player typed;
empty for anything else). What's in it is set with [`set_text`](#widgetsset_text).

**Unity:** `TextField.textEdition.placeholder`, `maxLength`, `value` · **Unreal:**
`UEditableTextBox::SetHintText`, `GetText` (no longest; Godot's `LineEdit.max_length`)

### widgets.on_check_changed, on_value_changed, on_text_changed, on_text_committed

**Syntax**
```rust
ctx.widgets().on_check_changed(check_box: Entity, function: CheckFunction<Self>)
ctx.widgets().on_value_changed(slider: Entity, function: ValueFunction<Self>)
ctx.widgets().on_text_changed(text_box: Entity, function: TextFunction<Self>)
ctx.widgets().on_text_committed(text_box: Entity, function: CommitFunction<Self>)
// fn ticked(&mut self, ctx: &mut ActorContext, check_box: Entity, checked: bool)
// fn moved(&mut self, ctx: &mut ActorContext, slider: Entity, value: f32)
// fn typed(&mut self, ctx: &mut ActorContext, text_box: Entity, text: &str)
// fn done(&mut self, ctx: &mut ActorContext, text_box: Entity, text: &str, how: TextCommit)
pub enum TextCommit { Enter, FocusLost, Escape }   // ps2_engine::widget::TextCommit
```
Calls `function` of this actor when the player changes the control: ticks or unticks
the check box, drags the slider to another value, types in or rubs out a letter of
the text box (`on_text_changed`), or is done with the text box (`on_text_committed`):
presses Enter in it (`TextCommit::Enter`), clicks somewhere else or the box is
hidden (`FocusLost`), or presses Escape (`Escape`, what's typed stays). It's called with the
control and what it holds now (already kept: `is_checked`, `value` and `text` say
the same). Not when code sets them. One function per control, actor and kind of
change: calling it again replaces it; a function for another kind of control (a
check box's for a slider) is refused with a warning. Until the control is removed,
the actor goes or Play stops. In C++ any function, such as a lambda:
`widgets.on_value_changed(volume, [this](float v) { ... })`,
`widgets.on_text_committed(name, [this](const std::string& text, ps2::TextCommit how) { ... })`;
`{}` stops it.

**While the player types in a text box** (from clicking it until Enter, Escape or a
click elsewhere), its keys are the box's, as a focused text box takes the keys in
Unreal: [`input.is_down` and `just_pressed`](#input) say no for every key (also for
the Enter or Escape that ends it), no input action is down (the Apartment's
player doesn't walk, run, jump or turn, nor its flashlight switch) and Escape
doesn't free the mouse. Changing the box or
its widget (`set_colour` and the like) keeps it typing; hiding it (`set_visible`,
its widget, or the Panel object it's on) ends the typing with `FocusLost`, removing
it ends it without a call.
A menu frees the mouse for its controls with [`input.set_mode`](#inputset_mode)
(`Widgets` or `GameAndWidgets`) and shows the cursor with
[`set_mouse_cursor_visible`](#inputset_mouse_cursor_visible); keys still held when
the typing ends stay up until pressed again.

**Example**: an options menu.
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    let root = ctx.widgets().create_on_screen(1);
    let Some(menu) = ctx.widgets().add(root, WidgetType::Column, "Menu") else { return };
    if let Some(subtitles) = ctx.widgets().add(menu, WidgetType::CheckBox, "Subtitles") {
        ctx.widgets().set_checked(subtitles, true);
        ctx.widgets().on_check_changed(subtitles, Self::subtitles_changed);
    }
    if let Some(volume) = ctx.widgets().add(menu, WidgetType::Slider, "Volume") {
        ctx.widgets().set_range(volume, 0.0, 10.0, 1.0);
        ctx.widgets().set_value(volume, 7.0);
        ctx.widgets().on_value_changed(volume, Self::volume_changed);
    }
    if let Some(name) = ctx.widgets().add(menu, WidgetType::TextBox, "Name") {
        ctx.widgets().set_hint(name, "YOUR NAME");
        ctx.widgets().set_max_length(name, 10);
        ctx.widgets().on_text_committed(name, Self::name_sent);
    }
}

fn subtitles_changed(&mut self, _ctx: &mut ActorContext, _check_box: Entity, checked: bool) {
    self.subtitles = checked;
}

fn volume_changed(&mut self, _ctx: &mut ActorContext, _slider: Entity, value: f32) {
    self.volume = value;
}

fn name_sent(&mut self, ctx: &mut ActorContext, _text_box: Entity, text: &str, how: TextCommit) {
    if how == TextCommit::Enter {
        ctx.log().info(&format!("Hello, {text}"));
    }
}
```

**Unity:** `RegisterValueChangedCallback`, `TextField` `FocusOutEvent` · **Unreal:**
`UCheckBox::OnCheckStateChanged`, `USlider::OnValueChanged`,
`UEditableTextBox::OnTextChanged`, `OnTextCommitted` (`ETextCommit` `OnEnter`,
`OnUserMovedFocus`, `OnCleared`)

### widgets.set_opacity, set_translation

**Syntax**
```rust
ctx.widgets().set_opacity(element: Entity, opacity: f32)
ctx.widgets().set_translation(element: Entity, x: f32, y: f32)
```
How solid an element is, with everything in it: 1 solid (at first), 0 gone but
still there to click (hide it with [`set_visible`](#widgetsset_visible) for that).
Where it's drawn moved from where its panel puts it, `x` design pixels right and
`y` down, without moving anything else (unlike [`set_position`](#widgetsset_position)).
Both change what's already drawn, so calling them every frame to animate something
your own way costs little. While a fade plays it decides the opacity, and a move the
translation: set during one, the value is overwritten when it ends (stop it first).
NaN or infinity is refused, here and in every widget function taking a number of
pixels or seconds.

**Unity:** `style.opacity`, `style.translate` · **Unreal:** `UWidget::SetRenderOpacity`,
`SetRenderTranslation`

### widgets.play_blink, play_fade, play_move

**Syntax**
```rust
ctx.widgets().play_blink(element: Entity, every: f32, shown: f32)
ctx.widgets().play_fade(element: Entity, from: f32, to: f32, seconds: f32, ease: Ease)
ctx.widgets().play_move(element: Entity, from: Vec2, to: Vec2, seconds: f32, ease: Ease)
// pub enum Ease { Linear, In, Out, InOut }   (ps2_engine::widget::Ease)
```
Changes over time that the engine plays on an element, changing what's drawn, never
building it again. `play_blink`: shown for the first `shown` part (0 to 1) of every
`every` seconds, until stopped. `play_fade`: from opacity `from` to `to` over
`seconds`; `play_move`: from translation `from` to `to` (design pixels, as
`set_translation`). A fade or move stays as it ends (its opacity or translation from
then on, so `set_opacity` / `set_translation` called while it plays are overwritten
when it ends); another of the same kind takes its place, and a blink, a fade and a
move can play together. `every` must be more than 0. `Ease`: `In` starts slowly, `Out` ends slowly, `InOut` both.
(C++: `ps2::Ease`, linear if left out; `ps2::Vec2`.)

**Example**: a REC dot that blinks, and a notice that fades in and slides down.
```rust
ctx.widgets().play_blink(rec_dot, 1.0, 0.6);
ctx.widgets().play_fade(notice, 0.0, 1.0, 0.5, Ease::Out);
ctx.widgets().play_move(notice, Vec2::new(0.0, -20.0), Vec2::ZERO, 0.5, Ease::Out);
```

**Unity:** a tween (DOTween), or `style.transitionProperty` · **Unreal:** a widget
animation on `RenderOpacity` or `RenderTransform`, `UUserWidget::PlayAnimation`
(looping with `NumLoopsToPlay` 0)

### widgets.stop_animations, is_animating

**Syntax**
```rust
ctx.widgets().stop_animations(element: Entity)
ctx.widgets().is_animating(element: Entity) -> bool
```
Stops the blink, fade and move playing on an element: it's back to its own opacity
and translation. Whether one plays (a fade or move that has ended doesn't: use it to
wait for one, or a [timer](#timers) of the same length).

**Unity:** `DOTween.Kill` · **Unreal:** `UUserWidget::StopAllAnimations`,
`IsAnyAnimationPlaying`

---

## transform

Where this actor and other objects are, how big they are, and what they're
attached to.

### transform.get

**Syntax**
```rust
ctx.transform().get() -> Transform
```
Where this actor is, how it's turned and its size. A copy: change it, then give
it back with `set`.

**Unity:** `transform` · **Unreal:** `AActor::GetActorTransform`

### transform.set

**Syntax**
```rust
ctx.transform().set(transform: Transform)
```
Moves, turns or sizes this actor.

**Example**
```rust
let mut t = ctx.transform().get();
t.translation.y += 0.5 * dt; // rises half a metre a second
ctx.transform().set(t);
```

**Unity:** setting `transform.position` · **Unreal:** `AActor::SetActorTransform`

### transform.location

**Syntax**
```rust
ctx.transform().location() -> Vec3
```
Where this actor is, in metres. Y is up.

**Unity:** `transform.position` · **Unreal:** `AActor::GetActorLocation`

### transform.get_of, set_of, location_of

**Syntax**
```rust
ctx.transform().get_of(of: Entity) -> Option<Transform>
ctx.transform().set_of(of: Entity, transform: Transform) -> bool
ctx.transform().location_of(of: Entity) -> Option<Vec3>
```
The same for another object. `None` (or `false`) if it's gone.

**Example**
```rust
// Back to where the player started.
if let Some(player) = ctx.world().player_pawn() {
    if let Some(mut at) = ctx.transform().get_of(player) {
        at.translation = self.start;
        ctx.transform().set_of(player, at);
    }
}
```

**Unreal:** `GetActorTransform`, `SetActorTransform`, `GetActorLocation` on the other actor

### transform.distance_to

**Syntax**
```rust
ctx.transform().distance_to(other: Entity) -> f32
```
Metres from this actor to another object. Infinite if it's gone.

**Example**
```rust
if let Some(player) = ctx.world().player_pawn() {
    if ctx.transform().distance_to(player) < 2.0 {
        let me = ctx.me();
        ctx.events().send(me, "too_close");
    }
}
```

**Unity:** `Vector3.Distance` · **Unreal:** `AActor::GetDistanceTo`

### transform.bounds_of

**Syntax**
```rust
ctx.transform().bounds_of(of: Entity) -> Option<Bounds>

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
let me = ctx.me();
if let Some(bounds) = ctx.transform().bounds_of(me) {
    let bottom = bounds.center.y - bounds.half_size.y;
}
```

**Unity:** `Renderer.bounds` · **Unreal:** `AActor::GetActorBounds`

### transform.attach

One object follows another: something carried in front of the view, a torch in
a hand, a lamp on a moving lift. What's attached moves the same frame as what
it's attached to.

**Syntax**
```rust
ctx.transform().attach(child: Entity, parent: Entity, offset: Transform)
```
Attaches `child` to `parent`, `offset` from it in the parent's own directions
(−Z ahead, +Y up). From then on it moves and turns with it, until
[`detach`](#transformdetach) or Play stops. While attached, its transform is
`offset`, relative to the parent. Nothing if either is gone, or `parent` is
attached to `child`. Turn a carried thing's collision off
([`set_collision_enabled`](#physicsset_collision_enabled)) so the player doesn't
bump into it. To keep something in front of the view, attach it to
[`camera.object`](#cameraobject).

**Example**
```rust
// Carried below the middle of the view, half a metre ahead.
if let Some(view) = ctx.camera().object() {
    ctx.transform().attach(held, view, Transform::from_xyz(0.0, -0.2, -0.5));
}
```

**Unity:** `transform.SetParent` · **Unreal:** `AActor::AttachToActor`, `AttachToComponent`

### transform.detach

**Syntax**
```rust
ctx.transform().detach(child: Entity)
```
Lets go of an attached object where it is now in the world. Nothing if it isn't
attached.

**Unity:** `transform.SetParent(null)` · **Unreal:** `AActor::DetachFromActor` (Keep World)

### transform.set_attach_lag

An attached thing that catches up with its place instead of keeping to it, so
it feels carried: a flashlight's beam that turns after the view, a camera that
trails a car.

**Syntax**
```rust
ctx.transform().set_attach_lag(child: Entity, location_speed: f32, rotation_speed: f32)
```
From now until Play stops, `child` moves toward the place
[`attach`](#transformattach) gives it at `location_speed` and turns toward its
turn at `rotation_speed`: each the share of the way it closes a second, as
`1 - e^(-speed × seconds)` (14 closes most of it in a tenth of a second). 0 keeps
it there at once, the default; both 0 put it back in its place. It's kept through
`attach` and `detach`, so it can be set before attaching. Worked out after the
player's view has moved for the frame, so a thing attached to
[`camera.object`](#cameraobject) or [`camera.arm_object`](#cameraarm_object) aims
from where the view is now. Below 0 counts as
0; nothing if `child` is gone. In C++ the same name.

**Example**: a beam held low and right of the eyes that turns after the view.
```rust
if let Some(arm) = ctx.camera().arm_object() {
    ctx.transform().attach(torch, arm, Transform::from_xyz(0.2, -0.25, 0.0));
    ctx.transform().set_attach_lag(torch, 0.0, 14.0);
}
```

**Unity:** Cinemachine's damping, or `Vector3.SmoothDamp` / `Quaternion.Slerp` in
`LateUpdate` · **Unreal:** `USpringArmComponent::CameraLagSpeed`,
`CameraRotationLagSpeed` (`bEnableCameraLag`, `bEnableCameraRotationLag`)

---

## world

The level as a whole: time, finding objects, adding and removing them.

### world.delta_seconds

**Syntax**
```rust
ctx.world().delta_seconds() -> f32
```
Seconds since the last frame: the same as `on_tick`'s `dt`, for the other events.

**Unity:** `Time.deltaTime` · **Unreal:** `UWorld::GetDeltaSeconds`

### world.time_seconds

**Syntax**
```rust
ctx.world().time_seconds() -> f32
```
Seconds since Play started.

**Example**
```rust
let glow = (ctx.world().time_seconds() * 3.0).sin() * 0.5 + 0.5; // 0 to 1 and back
```

**Unity:** `Time.timeSinceLevelLoad` · **Unreal:** `UWorld::GetTimeSeconds`

### world.find

**Syntax**
```rust
ctx.world().find(name: &str) -> Option<Entity>
```
The first object in the level with this name in the Outliner, or `None`.
Best with the name in a field of the class, so it's chosen in the editor.

**Unity:** `GameObject.Find` · **Unreal:** none at runtime (names are editor
labels there); `GetAllActorsOfClass` and comparing

### world.player_pawn

**Syntax**
```rust
ctx.world().player_pawn() -> Option<Entity>
```
The character the player controls.

**Unity:** `GameObject.FindWithTag("Player")` · **Unreal:** `UGameplayStatics::GetPlayerPawn`

### world.spawn

**Syntax**
```rust
ctx.world().spawn(data: &LevelObjectData) -> Entity
```
Adds an object to the level, as if placed in the editor. It's removed again when
Play stops. Not in C++ yet.

**Example**
```rust
let kind = ObjectKind::Mannequin;
let at = Transform::from_translation(ctx.transform().location() + Vec3::X);
let ghost = ctx.world().spawn(&LevelObjectData::new("Ghost", at, kind));
```

**Unity:** `Instantiate` · **Unreal:** `UWorld::SpawnActor`

### world.despawn

**Syntax**
```rust
ctx.world().despawn(entity: Entity)
```
Removes an object, with its children, until Play stops. Its `on_end` runs.

**Unity:** `Destroy` · **Unreal:** `AActor::Destroy`

### world.first_with_tag

**Syntax**
```rust
ctx.world().first_with_tag(tag: &str) -> Option<Entity>
```
The first object in the Outliner with `tag` (or one under it, see [tags](#tags)),
or `None`.

**Example**
```rust
if let Some(phone) = ctx.world().first_with_tag("Phone") {
    ctx.sound().start(phone);
}
```

**Unity:** `GameObject.FindWithTag` · **Unreal:** the first of `UGameplayStatics::GetAllActorsWithTag`

### world.all_with_tag

**Syntax**
```rust
ctx.world().all_with_tag(tag: &str) -> Vec<Entity>
```
Every object with `tag` (or one under it), in the Outliner's order. Objects
taken away with [`despawn`](#worlddespawn) aren't in it.

**Example**
```rust
for candle in ctx.world().all_with_tag("Candle") {
    ctx.events().send(candle, "blow_out");
}
```

**Unity:** `GameObject.FindGameObjectsWithTag` · **Unreal:** `UGameplayStatics::GetAllActorsWithTag`

---

## tags

Words an object is found by, any number of them: `Door`, `Pickup`, `Readable`,
`Enemy`. They're set in the object's Details, under **Tags** (type one and press
Enter; a comma or a space starts the next one), and saved in the level.

A tag can have parts, with dots: `Item.Key.Red`. Asking for a tag also finds the
ones under it, as Unreal's Gameplay Tags do: `Item.Key` finds `Item.Key.Red` and
`Item.Key.Blue`, and `Item` finds both too. It doesn't find `Item.Keypad`. Upper
and lower case count: `door` isn't `Door`.

### tags.has

**Syntax**
```rust
ctx.tags().has(of: Entity, tag: &str) -> bool
```
Whether the object has `tag`, or a tag under it. False if it's gone.

**Example**
```rust
fn on_event(&mut self, ctx: &mut ActorContext, name: &str, from: Entity) {
    if name == "touched" && ctx.tags().has(from, "Item.Key") {
        let me = ctx.me();
        ctx.events().send(me, "unlock");
    }
}
```

**Unity:** `CompareTag` · **Unreal:** `AActor::ActorHasTag`, `HasMatchingGameplayTag`

### tags.all

**Syntax**
```rust
ctx.tags().all(of: Entity) -> Vec<String>
```
The object's tags, in the order they are in its Details. Empty if it has none or
it's gone. As in Unreal's `Tags` array, what Details has is kept: a tag left empty
(**+** without typing a name) is there as `""` and matches nothing, and a tag
written twice is there twice. In C++ also `tags.count(e)` and `tags.at(e, i)`.

**Unity:** `gameObject.tag` · **Unreal:** `AActor::Tags`

### tags.add

**Syntax**
```rust
ctx.tags().add(of: Entity, tag: &str)
```
Gives the object a tag (without spaces or dots around it), until Play stops. For
a state others can see without knowing the class: a door tagged `Open` while it's
open. Nothing if it has it already, the tag is empty or the object is gone; its
other tags stay as they are (empty or repeated ones from Details too).

**Example**
```rust
let me = ctx.me();
ctx.tags().add(me, "Open");
```

**Unity:** setting `gameObject.tag` · **Unreal:** `Tags.AddUnique`, `AddGameplayTag`

### tags.remove

**Syntax**
```rust
ctx.tags().remove(of: Entity, tag: &str)
```
Takes that exact tag off the object (every time it's there), until Play stops;
tags under it stay (`Item` doesn't take off `Item.Key`), and so do its other tags.

**Unity:** setting `gameObject.tag` · **Unreal:** `Tags.Remove`, `RemoveGameplayTag`

---

## components

### components.get

**Syntax**
```rust
ctx.components().get::<C>(of: Entity) -> Option<&C>
```
Reads a component of any object: another actor's class, a `Character`'s
settings. `None` if it doesn't have one. Not in C++, which gets named functions
instead.

**Example**
```rust
let speed = ctx.components().get::<Character>(other).map_or(0.0, |c| c.walk_speed);
```

**Unity:** `GetComponent<T>()` · **Unreal:** `FindComponentByClass<T>()`, `Cast<T>()`

### components.get_mut

**Syntax**
```rust
ctx.components().get_mut::<C>(of: Entity) -> Option<Mut<C>>
```
Like `get`, but you can change it.

**Example**
```rust
let me = ctx.me();
if let Some(mut character) = ctx.components().get_mut::<Character>(me) {
    character.walk_speed = 4.0;
}
```

---

## physics

### physics.cast_ray

**Syntax**
```rust
ctx.physics().cast_ray(start: Vec3, end: Vec3, ignore: &[Entity]) -> Option<Hit>
```
The first solid thing on the line from `start` to `end`: what the player looks
at, whether a shot hits, what's below. This actor's own object, those in
`ignore`, removed ones and those whose collision is off are left out;
characters count. `None` if it hits nothing, or `start` and `end` are the same.
There are no trace channels yet: everything solid stops it.

What the player looks at is a ray from [`camera.view_point`](#cameraview_point):
the engine has no "use" or "pick up" of its own; a game writes those from this,
tags and events. The Apartment's `Hands` class (`test_level/src/Hands.cpp`) is a
whole example: E on a `Door` sends it `"use"`, E on a `Pickup` carries it in
front of the view.

**Example**
```rust
// In the game's player class: E on a door within 2.5 m tells it to open.
let view = ctx.camera().view_point();
let end = view.translation + view.forward() * 2.5;
if let Some(hit) = ctx.physics().cast_ray(view.translation, end, &[]) {
    if ctx.tags().has(hit.object, "Door") && ctx.input().just_pressed(KeyCode::KeyE) {
        ctx.events().send(hit.object, "use");
    }
}

// How high something is above the floor, leaving out what it carries.
let from = ctx.transform().location() + Vec3::Y;
if let Some(hit) = ctx.physics().cast_ray(from, from + Vec3::NEG_Y * 3.0, &[held]) {
    let height = hit.distance - 1.0;
}
```

**Unity:** `Physics.Linecast`, `Physics.Raycast` · **Unreal:**
`UWorld::LineTraceSingleByChannel` with `FCollisionQueryParams::AddIgnoredActors`
(and Blueprint's "Ignore Self"); from `GetPlayerViewPoint` for what the player
looks at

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
What [`physics.cast_ray`](#physicscast_ray) hit. In C++ `ps2::Hit` has the same,
without `tags`: ask [`tags.has`](#tagshas).

**Unity:** `RaycastHit` · **Unreal:** `FHitResult`

### physics.overlap_box

**Syntax**
```rust
ctx.physics().overlap_box(center: Vec3, half_size: Vec3, rotation: Quat, ignore: &[Entity]) -> Vec<Entity>
```
The solid objects in a box, nearest first: is there room to put something down,
is anyone in a doorway. `half_size` is half the box's size along each of its own
axes, turned by `rotation`. Characters count. This actor's own object, those in
`ignore`, removed ones and those whose collision is off are left out. Models
collide by their surface, so a box wholly inside one, not touching it, finds
nothing.

**Example**
```rust
// Room for a 30 cm box on the floor in front?
let spot = ctx.transform().location() + Vec3::new(0.0, 0.16, -1.0);
let free = ctx.physics().overlap_box(spot, Vec3::splat(0.15), Quat::IDENTITY, &[]).is_empty();
```

**Unity:** `Physics.OverlapBox` · **Unreal:** `UKismetSystemLibrary::BoxOverlapActors`

### physics.set_collision_enabled

**Syntax**
```rust
ctx.physics().set_collision_enabled(of: Entity, enabled: bool)
```
Whether the object collides, until Play stops. Off, the player walks through it
and rays miss it: a thing being carried. A physics prop without collision falls
through the floor.

**Example**
```rust
ctx.physics().set_collision_enabled(held, false); // picked up
```

**Unity:** `Collider.enabled` · **Unreal:** `AActor::SetActorEnableCollision`

### CollisionVolume

**Syntax**
```rust
pub struct CollisionVolume {
    pub shape: VolumeShape,  // Box { half_size }, Sphere { radius }, Capsule { radius, half_height }
    pub offset: [f32; 3],    // its middle, from the object in its own directions
    pub only_pawns: bool,    // only characters count
    pub only_tag: String,    // only objects with this tag (or one under it) count; "" for any
}
CollisionVolume::cuboid(half_size: Vec3) -> CollisionVolume
CollisionVolume::sphere(radius: f32) -> CollisionVolume
CollisionVolume::capsule(radius: f32, half_height: f32) -> CollisionVolume
volume.at(offset: Vec3) -> CollisionVolume
```
A space on an object that blocks nothing and notices what's in it: a trigger, a
zone that wakes a monster, the space a door swings through. One per object, set
in **Details > Collision Volume** or with [`physics.set_volume`](#physicsset_volume).
It moves, turns and sizes with its object; a capsule stands up along Y, and its
`half_height` goes from the middle to the top, the rounded end included.

What counts as in it: anything solid (characters, physics props, other objects)
except its own object, removed objects, those whose collision is off, and
**Static** ones (Details > Transform > Mobility: Static: the level's walls and floors), which
don't generate overlaps, as Unreal's static meshes have Generate Overlap Events
off. Turning that on and off per object, and collision channels, come with
collision presets (roadmap item 30). With
`only_pawns` only characters count (Details: Collision Presets `OverlapOnlyPawn`;
off is `OverlapAll`); with `only_tag` only objects with that tag. Volumes don't
notice each other. While playing, the engine works out once a frame what's in each
one, after the characters move, and tells the class on the volume's object (only
that one: unlike Unreal, the object that came in isn't told):
[`on_overlap_begin`](Actor.md#on_overlap_begin) and
[`on_overlap_end`](Actor.md#on_overlap_end). Nothing happens while editing. The
editor draws volumes as pink lines (Show > Volumes and zones), and the Collision
view mode draws them too, also while playing. In C++: `ps2::CollisionVolume`,
with the same fields and `cuboid`, `sphere`, `capsule`, `at`.

**Example**
```rust
// Only the player and other characters, a metre above the object.
let volume = CollisionVolume { only_pawns: true, ..CollisionVolume::cuboid(Vec3::new(1.0, 1.35, 1.75)) };
let volume = volume.at(Vec3::Y);
```

**Unity:** a `BoxCollider` / `SphereCollider` / `CapsuleCollider` with `isTrigger`
· **Unreal:** `UBoxComponent` (Box Extent), `USphereComponent`, `UCapsuleComponent`
with Generate Overlap Events and the presets `OverlapAll` / `OverlapOnlyPawn`

### physics.set_volume

**Syntax**
```rust
ctx.physics().set_volume(of: Entity, volume: CollisionVolume)
```
Gives an object a [collision volume](#collisionvolume), or changes the one it has,
until Play stops (a level object then gets its own from Details back). Its class
hears what comes in and goes out from the next frame. Nothing if it's gone.

**Example**
```rust
// The space in front of a door, which swings with it.
let me = ctx.me();
ctx.physics().set_volume(me, CollisionVolume::cuboid(Vec3::new(0.3, 1.0, 0.05)).at(Vec3::new(-0.1, 0.0, 0.0)));
```

**Unity:** `AddComponent<BoxCollider>()` with `isTrigger = true` · **Unreal:**
adding a `UBoxComponent` (`USphereComponent`, `UCapsuleComponent`): `NewObject`
and `RegisterComponent`, or `CreateDefaultSubobject` in the constructor; then
`SetBoxExtent`, `SetCollisionProfileName`

### physics.remove_volume

**Syntax**
```rust
ctx.physics().remove_volume(of: Entity)
```
Takes an object's volume away until Play stops. What was in it gets
`on_overlap_end` next frame.

**Unity:** `Destroy(collider)` · **Unreal:** `UActorComponent::DestroyComponent`

### physics.overlapping, overlapping_of

**Syntax**
```rust
ctx.physics().overlapping() -> Vec<Entity>
ctx.physics().overlapping_of(of: Entity) -> Vec<Entity>
```
What is in this actor's volume (or another object's), in the order it came in:
the objects `on_overlap_begin` told about and `on_overlap_end` not yet. Empty if
there's no volume, before the level has loaded, and while editing. Unlike
[`overlap_box`](#physicsoverlap_box) it asks nothing new: it's what the engine
worked out this frame.

**Example**
```rust
// A door waits while anyone is where it swings.
if !ctx.physics().overlapping().is_empty() {
    return;
}
```

**Unity:** none (keep a list in `OnTriggerEnter` / `OnTriggerExit`) · **Unreal:**
`AActor::GetOverlappingActors`, `UPrimitiveComponent::GetOverlappingActors`

### physics.is_overlapping

**Syntax**
```rust
ctx.physics().is_overlapping(other: Entity) -> bool
```
`other` is in this actor's volume.

**Example**
```rust
if let Some(player) = ctx.world().player_pawn() {
    let inside = ctx.physics().is_overlapping(player);
}
```

**Unity:** none · **Unreal:** `AActor::IsOverlappingActor`

---

## camera

### camera.view_point

**Syntax**
```rust
ctx.camera().view_point() -> Transform
```
Where the player's view is and the way it faces (`.forward()`). In first person,
the eyes. To keep something in front of the view, [attach](#transformattach) it
to [`camera.object`](#cameraobject) instead: it then moves the same frame as the
camera.

**Example**
```rust
let view = ctx.camera().view_point();
let held_at = view.translation + view.forward() * 0.6;
```

**Unity:** `Camera.main.transform` · **Unreal:** `AController::GetPlayerViewPoint`

### camera.object

**Syntax**
```rust
ctx.camera().object() -> Option<Entity>
```
The player's view, the camera they see through, as an object to
[attach](#transformattach) things to: what's attached to it stays in the same
place on screen. `None` if there's no player camera.

**Unity:** `Camera.main` · **Unreal:** the player's `UCameraComponent`

### camera.arm_object

**Syntax**
```rust
ctx.camera().arm_object() -> Option<Entity>
```
The root of the arm the player's view is on, as an object to
[attach](#transformattach) things to: at the player's eyes and turned where they
look, in first and third person alike. [`camera.object`](#cameraobject) is the
view at the arm's end, behind the player in third person and pulled in when a
wall is behind them; this stays at the eyes. What's attached to it moves with them
the same frame: a flashlight that shines from the player, a thing carried in
front of them. In first person it's where `object` is. Made the first time it's
asked for and kept; `None` if there's no player. In C++ the same name (false
`ps2::Entity` without a player).

**Example**: a beam held low and to the right of the eyes, in either view.
```rust
if let Some(arm) = ctx.camera().arm_object() {
    ctx.transform().attach(torch, arm, Transform::from_xyz(0.2, -0.25, 0.0));
}
```

**Unity:** a child of the player's head or camera pivot object · **Unreal:**
attaching to the character's `USpringArmComponent` (the camera boom) itself,
not to its socket where the camera is

### camera.arm_length, set_arm_length

**Syntax**
```rust
ctx.camera().arm_length() -> f32
ctx.camera().set_arm_length(metres: f32)
```
How far behind the player's eyes their view is, in metres, on an arm turned the
way they look: **0 is first person** (the view at the eyes, as play starts),
more is third person. Where something solid is in the way the view is pulled in
in front of it. Used from the next frame; below 0 counts as 0. It stays until
changed, so set it in the player's `on_begin`. 0, and nothing set, if there's no
player. In first person [`camera.view_point`](#cameraview_point) is worked out
from the eyes; in third person it's the camera on the arm.

A first / third person switch sets this and
[`movement.set_orient_to_movement`](#movementorient_to_movement-set_orient_to_movement)
together (see [Characters](Characters.md#the-players-controls)).

**Example**
```rust
if ctx.input().action_started("View") {
    self.third_person = !self.third_person;
    let arm = if self.third_person { self.arm_length } else { 0.0 };
    ctx.camera().set_arm_length(arm);
    ctx.movement().set_orient_to_movement(self.third_person);
}
```

**Unity:** Cinemachine's Third Person Follow `CameraDistance` · **Unreal:**
`USpringArmComponent::TargetArmLength` (with `bDoCollisionTest`), on the
character's camera boom

### camera.view_pitch_min, view_pitch_max, set_view_pitch_limits

**Syntax**
```rust
ctx.camera().view_pitch_min() -> f32
ctx.camera().view_pitch_max() -> f32
ctx.camera().set_view_pitch_limits(min: f32, max: f32)
```
How far down (`min`, below 0) and up (`max`) the player can look, in radians:
where [`motion.add_pitch_input`](#motionadd_yaw_input-add_pitch_input) stops. Just
short of straight down and up (-89.9° to 89.9°, as Unreal's) unless set. Kept
within straight down and up, the lower of the two taken as `min`; where the player
looks now is brought within them. They stay until changed, so set them in the
player's `on_begin`. Nothing (and 0 read back) if there's no player; a NaN is left
out. In C++ the same names.

**Example**: no looking at the ceiling or the floor straight on.
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    ctx.camera().set_view_pitch_limits(-1.45, 1.45); // about 83° down and up
}
```

**Unity:** a clamp in your own look script (the Starter Assets' `BottomClamp`,
`TopClamp`) · **Unreal:** `APlayerCameraManager::ViewPitchMin`, `ViewPitchMax`

---

## light

Lights from code: a spot light added to any object, and the settings of every
light, placed in the level (Point Light, Spot Light) or added, changed while
playing. A flashlight, a lamp switched off, a room's lights dimming are made from
these in the game (rule 13). Every change lasts until Play stops, when placed
lights are as they were and added ones are gone. The setters give `false` if `of`
isn't a light (or, for the cone, not a spot light). Baked lights are in the walls'
vertex colours: changing or hiding one changes only what it gives moving things
and dynamic light. In C++ the same names (`light.set_intensity(e, 2.0f)`), with
`ps2::Colour`.

**Unity:** `Light` (`enabled`, `intensity`, `color`, `range`, `spotAngle`) ·
**Unreal:** `USpotLightComponent`, `ULightComponent`, `ULocalLightComponent`

### light.add_spot_light

**Syntax**
```rust
ctx.light().add_spot_light(of: Entity) -> bool
```
Gives `of` a spot light until Play stops: a cone along its forward direction
(−Z), drawn per pixel so its edge stays round on big triangles, 1.8 bright, warm
white, 14 m and 24° from its middle to its edge until set. An Empty is a good
object for it; attach that to [`camera.arm_object`](#cameraarm_object) for a light
that shines from the player's eyes where they look. Only one spot light is drawn at a time, the first
shown; lamps placed in the level are lit per vertex, and there can be many.
`false` if `of` is gone or is a light already.

**Example**: the game's flashlight, on its own object.
```rust
let me = ctx.me();
ctx.light().add_spot_light(me);
ctx.light().set_cone_angle(me, 24.0);
if let Some(arm) = ctx.camera().arm_object() {
    ctx.transform().attach(me, arm, Transform::from_xyz(0.2, -0.25, 0.0));
}
```

**Unity:** `AddComponent<Light>()` with `type = LightType.Spot` · **Unreal:**
`AActor::AddComponentByClass` with a `USpotLightComponent` (or one made in the
constructor with `CreateDefaultSubobject` and attached to the camera)

### light.set_visible, is_visible

**Syntax**
```rust
ctx.light().set_visible(of: Entity, visible: bool) -> bool
ctx.light().is_visible(of: Entity) -> bool
```
Switches a light off (`false`) or on again, keeping its settings. `is_visible`
is `false` for anything that isn't a light.

**Example**: F switches it.
```rust
if ctx.input().action_started("Flashlight") {
    let on = !ctx.light().is_visible(me);
    ctx.light().set_visible(me, on);
}
```

**Unity:** `light.enabled` · **Unreal:** `USceneComponent::SetVisibility`,
`IsVisible` on the light component

### light.set_intensity, intensity

**Syntax**
```rust
ctx.light().set_intensity(of: Entity, intensity: f32) -> bool
ctx.light().intensity(of: Entity) -> f32
```
How bright it is, 0 or more (below 0 counts as 0); as Details' Intensity. A
light set to flicker flickers around the new value, and `intensity` gives that
steady value. 0 if it isn't a light.

**Example**: a lamp at half strength while the power fails.
```rust
if let Some(lamp) = ctx.world().find("Hall Lamp") {
    let full = ctx.light().intensity(lamp);
    ctx.light().set_intensity(lamp, full * 0.5);
}
```

**Unity:** `light.intensity` · **Unreal:** `ULightComponent::SetIntensity`, `Intensity`

### light.set_colour, colour

**Syntax**
```rust
ctx.light().set_colour(of: Entity, colour: Color) -> bool
ctx.light().colour(of: Entity) -> Color
```
Its colour, as a colour picker shows it; alpha is left out (always 1).
`colour` gives transparent black (`Color::NONE`) if it isn't a light.

**Example**: the hall lamp goes red when the alarm starts.
```rust
if let Some(lamp) = ctx.world().find("Hall Lamp") {
    ctx.light().set_colour(lamp, Color::srgb(1.0, 0.1, 0.05));
}
```

**Unity:** `light.color` · **Unreal:** `ULightComponent::SetLightColor`, `GetLightColor`

### light.set_range, range

**Syntax**
```rust
ctx.light().set_range(of: Entity, metres: f32) -> bool
ctx.light().range(of: Entity) -> f32
```
How far it reaches, in metres, at least 0.01; its light fades to nothing there.
0 if it isn't a light.

**Example**: the flashlight reaches less as its batteries run down.
```rust
let reach = ctx.light().range(me);
ctx.light().set_range(me, (reach - 0.5).max(4.0));
```

**Unity:** `light.range` · **Unreal:** `ULocalLightComponent::SetAttenuationRadius`,
`AttenuationRadius`

### light.set_cone_angle, cone_angle

**Syntax**
```rust
ctx.light().set_cone_angle(of: Entity, degrees: f32) -> bool
ctx.light().cone_angle(of: Entity) -> f32
```
A spot light's cone: degrees from its middle to its edge, 0 to 89 (kept
within). The edge is soft, fading in over its outer part, so there's no second,
inner angle. Works on added spot lights and Spot Lights placed in the level;
`false` (and 0 read back) for a point light or anything else.

**Example**: a narrower, brighter beam.
```rust
ctx.light().set_cone_angle(me, 15.0);
ctx.light().set_intensity(me, 2.5);
```

**Unity:** `light.spotAngle` (the whole cone, twice ours) · **Unreal:**
`USpotLightComponent::SetOuterConeAngle`, `OuterConeAngle`

---

## screen

### screen.set_vhs

**Syntax**
```rust
ctx.screen().set_vhs(look: Option<VhsLook>)
```
Puts a [VHS look](Vhs.md) on what the player sees, such as a camcorder's REC,
clock and battery, or takes it off with `None`. It's taken off by itself when
Play stops. Not in C++ yet. The look and its writing are part of the 3D picture,
like a post-process: at a low render scale the writing's pixels are big too, as
if burnt into the tape. Writing that should stay sharp is a screen widget.

**Example**
```rust
// Picked up the camcorder: everything is seen through it now.
ctx.screen().set_vhs(Some(VhsLook::camcorder()));
```

**Unity:** a Volume with post-processing + a Canvas · **Unreal:** a post-process
material + a UMG widget on the viewport

### screen.set_draw_mode

**Syntax**
```rust
ctx.screen().set_draw_mode(mode: DrawMode)
ctx.screen().draw_mode() -> DrawMode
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
| `BakedLighting` | the baked light alone, without dynamic lights or the spot light |

`DrawMode::from_name("lighting only")` finds one by name.

**Example**
```rust
if ctx.input().just_pressed(KeyCode::F6) {
    let next = if ctx.screen().draw_mode() == DrawMode::Wireframe { DrawMode::Lit } else { DrawMode::Wireframe };
    ctx.screen().set_draw_mode(next);
}
```

**Unity:** Scene view draw modes (editor only) · **Unreal:** view modes, the
`viewmode` console command · **Godot:** `Viewport.debug_draw`

### screen.set_show_flag

**Syntax**
```rust
ctx.screen().set_show_flag(flag: ShowFlag, on: bool)
ctx.screen().show_flag(flag: ShowFlag) -> bool
```
Whether `ShowFlag::Fog`, `ShowFlag::Sky` or `ShowFlag::Particles` are drawn,
until Play stops. The level's settings stay as they are: World Settings' fog is
only not drawn.

**Example**
```rust
// Stepped into the dream: no fog, no rain.
ctx.screen().set_show_flag(ShowFlag::Fog, false);
ctx.screen().set_show_flag(ShowFlag::Particles, false);
```

**Unity:** `RenderSettings.fog` · **Unreal:** `FEngineShowFlags`, the `show fog`
console command

---

## log

### log.info, log.warning, log.error

**Syntax**
```rust
ctx.log().info(message: &str)
ctx.log().warning(message: &str)
ctx.log().error(message: &str)
```
A message in the log, after the actor's name (as in the Outliner).

**Example**
```rust
ctx.log().warning("there is no object named Door");
```

**Unity:** `Debug.Log`, `LogWarning`, `LogError` · **Unreal:** `UE_LOG` with
`Display`, `Warning`, `Error`

---

## motion

For classes built on [`Pawn` or `Character`](Characters.md) (C++: a member of
`ps2::Pawn`). Unreal has these on `APawn`.

### motion.add_input

**Syntax**
```rust
ctx.motion().add_input(direction: Vec3, scale: f32)
```
Moves this pawn in `direction` (world space) **this frame**, `scale` times as
fast: 1 is full speed, 0.5 half. Call it every frame it should move, from
`on_tick`: the movement uses up what was added each frame, and inputs added in
the same frame add up, to full speed at most (the player's class walks it the
same way, from its input actions). Up and down are left out; a `Character` turns to face where it goes. Nothing
if it isn't a pawn. In C++ `scale` can be left out (1).

**Example**
```rust
if ctx.input().is_down(KeyCode::ArrowUp) {
    let ahead = ctx.transform().get().forward();
    ctx.motion().add_input(*ahead, 0.5); // half speed
}
```

**Unity:** `CharacterController.Move` · **Unreal:** `APawn::AddMovementInput(WorldDirection, ScaleValue)`

### motion.control_rotation

**Syntax**
```rust
ctx.motion().control_rotation() -> Quat
```
Where this pawn looks: turned by its yaw, then its pitch, no roll, turned with
[`add_yaw_input` / `add_pitch_input`](#motionadd_yaw_input-add_pitch_input) (the
player's by the game's look action); a character's starts as its object faces. To walk where
the view faces, take its `* Vec3::NEG_Z` (ahead) and `* Vec3::X` (right), keep
them level and give them to [`motion.add_input`](#motionadd_input). Identity if
it isn't a pawn.

**Example**
```rust
// Move's keys: W (0, 1, 0), S (0, -1, 0), D (1, 0, 0), A (-1, 0, 0).
let wish = ctx.input().action_value("Move");
let look = ctx.motion().control_rotation();
let forward = (look * Vec3::NEG_Z).with_y(0.0).normalize_or_zero();
let right = (look * Vec3::X).with_y(0.0).normalize_or_zero();
ctx.motion().add_input(forward, wish.y);
ctx.motion().add_input(right, wish.x);
```

**Unity:** the camera's `transform.rotation` · **Unreal:** `APawn::GetControlRotation`
(`AController::GetControlRotation`)

### motion.add_yaw_input, add_pitch_input

**Syntax**
```rust
ctx.motion().add_yaw_input(radians: f32)
ctx.motion().add_pitch_input(radians: f32)
```
Turn where this pawn looks ([`control_rotation`](#motioncontrol_rotation)): yaw
**right** for more than 0, pitch **up** for more than 0, in radians, at once
(several in one frame add up). The pitch stops at the player's
[view pitch limits](#cameraview_pitch_min-view_pitch_max-set_view_pitch_limits)
(another pawn's just short of straight up and down). A first person player's body
turns with the yaw. Nothing if it isn't a pawn, or for a number that isn't finite.

The engine doesn't turn the player's view itself: the game binds an action to the
mouse's movement ([`"MouseXY"`](#input-actions-and-mapping-contexts)) with its
sensitivity as the value and gives the action's value to these each frame, as
Unreal's templates do with `IA_Look`. A gamepad stick's value would be scaled by
`dt` first (degrees a second), the mouse's isn't (it's already this frame's).

**Example**
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    // 0.0025 radians a pixel; a negative y would invert it.
    ctx.input().bind_key("Player", "Look", MouseAxis::XY, Vec3::new(0.0025, 0.0025, 0.0));
    ctx.input().add_context("Player", 0, true);
}

fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
    let turn = ctx.input().action_value("Look");
    ctx.motion().add_yaw_input(turn.x);
    ctx.motion().add_pitch_input(turn.y);
}
```

**Unity:** rotating the camera's target by `Look` in your own script (the Starter
Assets' `CameraRotation`) · **Unreal:** `APawn::AddControllerYawInput`,
`AddControllerPitchInput` (degrees there)

---

## nav

Sending a character somewhere, for classes built on [`Character`](Characters.md)
(C++: a member of `ps2::Character`). It goes there by itself, frame after frame,
and its class's [`on_move_done`](Actor.md#on_move_done) says how the move ended.
Unreal does this with an `AAIController`; here the character has it. For now it
goes **straight** at the goal: finding a way around walls comes with navigation
meshes (roadmap).

### nav.move_to

**Syntax**
```rust
ctx.nav().move_to(place: Vec3, within: f32) -> MoveResult
```
Sends this character to `place`, until it's within `within` metres of it across
(and less than its height above or below). Gives back:

| `MoveResult` | Means | Unreal (`EPathFollowingRequestResult`) |
|---|---|---|
| `Done` | it's on its way; `on_move_done` comes when it ends | `RequestSuccessful` |
| `AtGoal` | it's already there; `on_move_done(Arrived)` still comes, later this frame | `AlreadyAtGoal` |
| `Failed` | it can't go: it isn't a character, or `place` isn't a real point | `Failed` |

Then `on_move_done` gets how the move ended:

| `MoveEnd` | When | Unreal (`EPathFollowingResult`) |
|---|---|---|
| `Arrived` | within `within` | `Success` |
| `Blocked` | something's in the way: it moved less than 10 cm in a second (so a character whose walking speed is under 0.1 m/s ends `Blocked` after a second, too) | `Blocked` |
| `Stopped` | [`nav.stop()`](#navstop), or the object it went to was removed | `Aborted` |

A new `move_to` while a move is under way replaces it, **without** an
`on_move_done` for the old one (Unreal calls it with `Aborted` first; here it
would only arrive after the new move began and be taken for its end). It walks
at full speed ([`movement.max_walk_speed`](#movementmax_walk_speed-set_max_walk_speed));
what it adds is movement input, as with [`motion.add_input`](#motionadd_input).

**Example**
```rust
let result = ctx.nav().move_to(Vec3::new(4.0, 0.0, -2.0), 0.5);
if result == MoveResult::Failed {
    ctx.log().warning("can't go there");
}
```

**Unity:** `NavMeshAgent.SetDestination` · **Unreal:** `AAIController::MoveToLocation(Dest, AcceptanceRadius)`

### nav.move_to_object

**Syntax**
```rust
ctx.nav().move_to_object(goal: Entity, within: f32) -> MoveResult
```
The same toward another object, following it as it moves. `Failed` if it's
gone; the move ends `Stopped` if it's removed on the way.

**Example**
```rust
// A monster that comes after the player once, until the move ends.
if let Some(player) = ctx.world().player_pawn() {
    if !self.chasing {
        self.chasing = ctx.nav().move_to_object(player, 1.2) == MoveResult::Done;
    }
}
```
with `self.chasing = false;` in its `on_move_done`.

**Unity:** `NavMeshAgent.SetDestination(target.position)` every frame · **Unreal:** `AAIController::MoveToActor(Goal, AcceptanceRadius)`

### nav.stop

**Syntax**
```rust
ctx.nav().stop()
```
Stops the move under way; it stands still from this frame. `on_move_done(Stopped)`
comes later this frame, unless a new move was started by then. Nothing if no
move is under way.

**Example**
```rust
if ctx.rendering().was_drawn(0.2) && ctx.sight().has_line_to(player) {
    ctx.nav().stop(); // seen: freeze
}
```

**Unity:** `NavMeshAgent.isStopped = true` · **Unreal:** `AController::StopMovement`

---

## movement

How a [`Character`](Characters.md) moves (C++: a member of `ps2::Character`). Its
other settings are fields of `Character`, reached with
[`components`](#components) in Rust.

### movement.max_walk_speed, set_max_walk_speed

**Syntax**
```rust
ctx.movement().max_walk_speed() -> f32
ctx.movement().set_max_walk_speed(speed: f32)
```
This character's walking speed, in metres per second: full speed for
[`motion.add_input`](#motionadd_input) and [`nav`](#nav). 0 if it isn't a
character, and setting it then does nothing. Below 0 counts as 0.

**Example**
```rust
fn on_begin(&mut self, ctx: &mut ActorContext) {
    ctx.movement().set_max_walk_speed(self.speed);
}
```

**Unity:** a speed of your own, `NavMeshAgent.speed` · **Unreal:**
`UCharacterMovementComponent::MaxWalkSpeed`

### movement.max_walk_speed_of, set_max_walk_speed_of

**Syntax**
```rust
ctx.movement().max_walk_speed_of(of: Entity) -> f32
ctx.movement().set_max_walk_speed_of(of: Entity, speed: f32) -> bool
```
The same for another character, such as the player: 0, and `false` when
setting, if it isn't a character or is gone.

**Example**
```rust
// A scare that slows the player down.
if let Some(player) = ctx.world().player_pawn() {
    let speed = ctx.movement().max_walk_speed_of(player);
    ctx.movement().set_max_walk_speed_of(player, speed * 0.5);
}
```

**Unity:** that object's own speed setting · **Unreal:**
`Other->GetCharacterMovement()->MaxWalkSpeed`

Running is the same function: a game sets a higher speed while its run key is
down, and its walking speed again when it's let go (see
[Characters](Characters.md#the-players-controls)); the engine has no run of
its own.

### movement.jump

**Syntax**
```rust
ctx.movement().jump()
```
Jumps in this frame's movement, as high as the character's `jump_height`, if
it's standing on something then. Asked in the air, nothing happens, and the ask
isn't kept until it lands; the jump is as high however long a key is held.
Nothing if it isn't a character.

**Example**
```rust
if ctx.input().action_started("Jump") {
    ctx.movement().jump();
}
```

**Unity:** `velocity.y = Mathf.Sqrt(jumpHeight * -2f * gravity)` with a
`CharacterController` · **Unreal:** `ACharacter::Jump` (`JumpMaxHoldTime` 0,
`JumpMaxCount` 1)

### movement.stop_jumping

**Syntax**
```rust
ctx.movement().stop_jumping()
```
Takes back a jump asked for this frame that hasn't happened yet. As a jump
doesn't get higher for holding its key, that's all it does.

**Unity:** — · **Unreal:** `ACharacter::StopJumping`

### movement.orient_to_movement, set_orient_to_movement

**Syntax**
```rust
ctx.movement().orient_to_movement() -> bool
ctx.movement().set_orient_to_movement(on: bool)
```
Whether this character turns to face the way it walks (at its `turn_speed`).
Off, it faces the way it looks, its
[`motion.control_rotation`](#motioncontrol_rotation)'s yaw. On for characters
as they start, so a monster faces where it goes; off for the player, who faces
where they look (turned by the game's look action). A third person view turns it on. `false`, and
nothing set, if it isn't a character.

**Example**
```rust
ctx.movement().set_orient_to_movement(self.third_person);
```

**Unity:** turning the transform to the velocity yourself · **Unreal:**
`UCharacterMovementComponent::bOrientRotationToMovement`, and
`APawn::bUseControllerRotationYaw` when off

---

## sight

What a pawn can see from its eyes, for classes built on [`Pawn` or
`Character`](Characters.md) (C++: a member of `ps2::Pawn`). Unreal has this on
the pawn's controller.

### sight.has_line_to

**Syntax**
```rust
ctx.sight().has_line_to(target: Entity) -> bool
```
True if nothing solid is between this pawn's eyes and `target`: a straight line
to the target's eyes, or, if that's blocked, to its middle (halfway up a
character; where any other object is). The eyes are a character's
[`eye_height`](Characters.md) above its feet, or where the object is. The two of
them are left out of the check, so their own bodies don't block it. It doesn't
look at which way the pawn faces, how far it is or how dark it is: a game adds
those (a cone, a distance, a light level). `false` if `target` is gone.

**Example**
```rust
if let Some(player) = ctx.world().player_pawn() {
    if ctx.sight().has_line_to(player) {
        ctx.log().info("I see you");
    }
}
```

**Unity:** `Physics.Linecast` · **Unreal:** `AController::LineOfSightTo(Other)`
(it also tries the sides of a far, wide target; this checks two points)

### sight.has_line_from

**Syntax**
```rust
ctx.sight().has_line_from(from: Vec3, target: Entity) -> bool
```
The same from another place, such as a camera or a window, instead of this
pawn's eyes. This actor and `target` are still left out. `false` if `from` isn't
a real point.

**Example**
```rust
// Could the player's view see this actor?
let view = ctx.camera().view_point().translation;
let me = ctx.me();
let in_sight = ctx.sight().has_line_from(view, me);
```

**Unity:** `Physics.Linecast(from, target.position)` · **Unreal:**
`AController::LineOfSightTo(Other, ViewPoint)`

---

## rendering

Whether objects were drawn (C++: a member of `ps2::Actor`).

### rendering.was_drawn

**Syntax**
```rust
ctx.rendering().was_drawn(within: f32) -> bool
```
True if the renderer drew this actor in the last `within` seconds: one of its
own meshes was in a 3D camera's view and not hidden, in the list Bevy's renderer
draws from (each camera's `VisibleEntities`). Any 3D camera counts: the player's
view, and a security camera (a `Camera` object) while its picture is on a
screen; 2D cameras (widgets) don't. What was drawn last frame always counts,
even with `within` 0 (Unreal too allows at least one frame); 0.2 seconds is
Unreal's default and C++'s (`rendering.was_drawn()`). Things attached to it
count for themselves, not for it. Only drawing while playing counts: Play starts
with nothing drawn, so what the editor's view showed before doesn't.

**Being in the view is enough:** the engine has no occlusion culling yet, so an
actor behind a wall but inside the view is drawn (and then covered). To know the
player could really see it, ask [`sight`](#sight) too, as the Apartment's
`Stalker` does:

**Example**
```rust
// A monster that only moves while nobody looks at it.
fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
    let Some(player) = ctx.world().player_pawn() else { return };
    if ctx.rendering().was_drawn(0.2) && ctx.sight().has_line_to(player) {
        ctx.nav().stop(); // seen: freeze
    }
}
```

**Unity:** `Renderer.isVisible` (also any camera, by its view) · **Godot:**
`VisibleOnScreenNotifier3D.is_on_screen()` · **Unreal:**
`AActor::WasRecentlyRendered(Tolerance)` (Unreal's occlusion culling also leaves
out many hidden ones)

### rendering.was_drawn_of

**Syntax**
```rust
ctx.rendering().was_drawn_of(of: Entity, within: f32) -> bool
```
The same for another object; `false` if it's gone.

**Example**
```rust
if let Some(player) = ctx.world().player_pawn() {
    let on_screen = ctx.rendering().was_drawn_of(player, 0.2);
}
```

**Unity:** `other.GetComponent<Renderer>().isVisible` · **Unreal:**
`Other->WasRecentlyRendered(Tolerance)`

---

## timers

This actor's own functions called later, once or again and again: a door that
closes by itself, a light that flickers, a countdown. A timer calls a function
of the class that set it; in C++ any function, usually a lambda:
`timers.after(2.0f, [this] { close(); })`. Timers belong to their actor: when
it's removed, or Play stops, its timers are gone and never call (Unreal clears an
actor's timers in `EndPlay` too).

**Unity:** `Invoke`, `InvokeRepeating`, `CancelInvoke` · **Unreal:**
`FTimerManager` (`GetWorldTimerManager()`)

### timers.after

**Syntax**
```rust
ctx.timers().after(seconds: f32, function: TimerFunction<Self>) -> TimerHandle
// with fn function(&mut self, ctx: &mut ActorContext)
```
Calls `function` once, `seconds` from now; 0 or less is next frame. Gives its
[handle](#timerhandle), for [`timers.cancel`](#timerscancel). In Rust the
function is one of the class's own, `Self::name`; a function of another class
gives no handle and a warning.

**Example**
```rust
fn on_event(&mut self, ctx: &mut ActorContext, name: &str, _from: Entity) {
    if name == "use" {
        self.open = true;
        ctx.timers().after(2.0, Self::close_again);
    }
}

fn close_again(&mut self, _ctx: &mut ActorContext) {
    self.open = false;
}
```

**Unity:** `Invoke` · **Unreal:** `FTimerManager::SetTimer` (not looping), the
Delay node

### timers.every

**Syntax**
```rust
ctx.timers().every(seconds: f32, function: TimerFunction<Self>) -> TimerHandle
```
Calls `function` every `seconds`, the first time `seconds` from now, until
[cancelled](#timerscancel); at most once a frame. 0 seconds or less gives no
handle: what runs every frame belongs in `on_tick`.

**Example**
```rust
self.flicker = ctx.timers().every(0.1, Self::flicker);
```

**Unity:** `InvokeRepeating` · **Unreal:** `FTimerManager::SetTimer` with `bLoop`

### timers.cancel

**Syntax**
```rust
ctx.timers().cancel(handle: TimerHandle)
```
Stops a timer: it won't call (again). Nothing if it already ran out, was
cancelled, or is none. Fine from inside the timer's own function.

**Example**
```rust
ctx.timers().cancel(self.flicker);
```

**Unity:** `CancelInvoke` · **Unreal:** `FTimerManager::ClearTimer`

### timers.is_active, timers.remaining

**Syntax**
```rust
ctx.timers().is_active(handle: TimerHandle) -> bool
ctx.timers().remaining(handle: TimerHandle) -> Option<f32>
```
Whether the timer will still call: false once a one-off timer has called (also
while its function runs) or any was cancelled. `remaining` is the seconds until
its next call, `None` if it isn't active (C++: `std::nullopt`).

**Example**
```rust
if let Some(left) = ctx.timers().remaining(self.fuse) {
    let shown = format!("{:.0}", left.ceil()); // a countdown on a widget
}
```

**Unity:** `IsInvoking` · **Unreal:** `FTimerManager::IsTimerActive`,
`GetTimerRemaining` (-1 there for none)

### TimerHandle

**Syntax**
```rust
pub struct TimerHandle; // Copy, Default (none)
handle.is_none() -> bool
```
Which timer. The default, and what a timer that couldn't be set gives, is none.
A handle is never used again for another timer. In C++ `ps2::TimerHandle`, false
if it names none.

**Unreal:** `FTimerHandle`

---

## settings

The player's screen settings: resolution, window or full screen, frame rate
limit, vsync and render scale, for a game's options menu (C++: a member of
`ps2::Actor`). The setters only **choose**; nothing changes on screen until
[`settings.apply`](#settingsapply), which also saves them for the player. The
getters give what's chosen (maybe not applied yet), as Unreal's do.

Where the values come from: the project's defaults in `project.ron` (sections
`screen` and `rendering`, Unreal's `DefaultGameUserSettings.ini`), with the
player's own file over them, `%LOCALAPPDATA%\<project name>\user_settings.ron`
(Unreal: `GameUserSettings.ini` in the player's `Saved` folder). A line missing
from the player's file is the project's; a line with a wrong value makes the
whole file be ignored (said in the log). The project's name is made safe as a
folder name (`<>:"/\|?*` become `_`). `--window 1280x720` on the command line
opens a window that size for this run, whatever the files say, until game code
applies settings, and is never saved (Unreal: `-ResX -ResY -windowed`);
`--user-settings file.ron` uses another file.

A standalone game puts all of it on its window. In the editor's Play only the
render scale is used: the editor's window keeps its size and mode (Unreal's Play
in viewport too). The editor starts from the project's defaults, never reads or
writes a player's file (`save` gives `false` there), and puts back at Stop
whatever Play changed.

**Unity:** `Screen.SetResolution`, `Screen.fullScreenMode`,
`Application.targetFrameRate`, `QualitySettings.vSyncCount`, URP's render scale ·
**Unreal:** `UGameUserSettings` (`GEngine->GetGameUserSettings()`)

**Example**: the Apartment's `ScreenOptions` (`test_level/src/ScreenOptions.cpp`):
Alt+Enter switches between a window and borderless, F10 goes through render
scales, F11 through window sizes.
```rust
fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
    if ctx.input().just_pressed(KeyCode::F10) {
        let scale = if ctx.settings().render_scale() < 1.0 { 1.0 } else { 0.4 };
        ctx.settings().set_render_scale(scale);
        ctx.settings().apply();
    }
}
```

### settings.set_screen_resolution, screen_resolution

**Syntax**
```rust
ctx.settings().set_screen_resolution(size: UVec2)
ctx.settings().screen_resolution() -> UVec2
```
The screen's size in real pixels (not the system's scaled points): a window's
inside, or the monitor's mode in full screen. Borderless always covers the
monitor at its own resolution, so it doesn't use this; the render scale sets how
many pixels are drawn there. Kept to 64 to 16384 each way. 1600 x 900 unless the
project says otherwise. A window bigger than the monitor is made smaller, the
same shape, to fit; applying other settings leaves a window the player moved
where it is.

**Example**
```rust
ctx.settings().set_screen_resolution(UVec2::new(1920, 1080));
ctx.settings().apply();
```

**Unity:** `Screen.SetResolution(width, height, mode)` · **Unreal:**
`UGameUserSettings::SetScreenResolution`, `GetScreenResolution` (an `FIntPoint`)

### settings.desktop_resolution

**Syntax**
```rust
ctx.settings().desktop_resolution() -> UVec2
```
The main monitor's own resolution in pixels: the most a borderless game shows,
and a good "Native" entry in a menu. Zero when there's no screen (in tests).

**Unity:** `Screen.currentResolution` · **Unreal:**
`UGameUserSettings::GetDesktopResolution`

### settings.supported_resolutions

**Syntax**
```rust
ctx.settings().supported_resolutions() -> Vec<UVec2>
```
The sizes the main monitor can be switched to for full screen, each once,
smallest first, none under 640 x 480; empty without a screen. A window can be any
size, but these make a good list to choose from (keep them under
`desktop_resolution` for a window, so its frame fits). C++ gives a
`std::vector<ps2::UVec2>`.

**Example**
```rust
let desktop = ctx.settings().desktop_resolution();
let window_sizes: Vec<UVec2> =
    ctx.settings().supported_resolutions().into_iter().filter(|s| s.x < desktop.x && s.y < desktop.y).collect();
```

**Unity:** `Screen.resolutions` · **Unreal:**
`UKismetSystemLibrary::GetSupportedFullscreenResolutions`

### settings.set_window_mode, window_mode

**Syntax**
```rust
ctx.settings().set_window_mode(mode: WindowMode)
ctx.settings().window_mode() -> WindowMode
// WindowMode::Windowed, WindowMode::Borderless, WindowMode::Fullscreen
```
`Windowed`: a window with a frame, `screen_resolution` big, in the middle of the
main monitor. `Borderless`: no frame, over the whole main monitor at its own
resolution (quick to switch to and from, the usual choice). `Fullscreen`: the
monitor switched to `screen_resolution`, at its fastest refresh for that size
(its own mode if it hasn't that size). Windowed unless the project says
otherwise. C++: `ps2::WindowMode::Borderless`.

**Example**
```rust
ctx.settings().set_window_mode(WindowMode::Borderless);
ctx.settings().apply();
```

**Unity:** `Screen.fullScreenMode` (`Windowed`, `FullScreenWindow`,
`ExclusiveFullScreen`) · **Unreal:** `UGameUserSettings::SetFullscreenMode`,
`GetFullscreenMode`, `EWindowMode` (`Windowed`, `WindowedFullscreen`, `Fullscreen`)

### settings.set_frame_rate_limit, frame_rate_limit

**Syntax**
```rust
ctx.settings().set_frame_rate_limit(fps: f32)
ctx.settings().frame_rate_limit() -> f32
```
The most frames a second, 5 to 1000; 0, the default, for no limit (vsync still
holds it to the screen's rate). The game waits at the end of a frame that came
too soon, keeping to a steady beat.

**Unity:** `Application.targetFrameRate` · **Unreal:**
`UGameUserSettings::SetFrameRateLimit`, `GetFrameRateLimit`

### settings.set_vsync_enabled, vsync_enabled

**Syntax**
```rust
ctx.settings().set_vsync_enabled(on: bool)
ctx.settings().vsync_enabled() -> bool
```
Waits for the screen between frames, so pictures never tear. On by default
(as in Unity; Unreal's default is off).

**Unity:** `QualitySettings.vSyncCount` · **Unreal:**
`UGameUserSettings::SetVSyncEnabled`, `IsVSyncEnabled`

### settings.set_render_scale, render_scale

**Syntax**
```rust
ctx.settings().set_render_scale(scale: f32)
ctx.settings().render_scale() -> f32
```
The 3D picture's size as a share of the screen's, 0.1 to 1, stretched sharp to
fill it: 1 draws every pixel; less gives the PS2's big pixels (0.4 on a 1080p
screen is about a PS2's 448 lines) and is quicker. The project's
`rendering.render_scale` unless the player chose another. Widgets and the VHS
writing keep their share of the screen at any scale.

**Example**
```rust
ctx.settings().set_render_scale(0.4); // the PS2 look
ctx.settings().apply();
```

**Unity:** URP Asset's Render Scale · **Unreal:**
`UGameUserSettings::SetResolutionScaleNormalized` (screen percentage / 100,
`r.ScreenPercentage`)

### settings.apply

**Syntax**
```rust
ctx.settings().apply()
```
Puts everything chosen in use (window, resolution, vsync, frame rate limit,
render scale) and saves it in the player's file, so the game starts with it
next time.

**Unity:** setting `Screen` and `QualitySettings` values takes effect at once,
`PlayerPrefs.Save` · **Unreal:** `UGameUserSettings::ApplySettings`

### settings.save

**Syntax**
```rust
ctx.settings().save() -> bool
```
Saves what's chosen in the player's file without using it yet (it's used from
the next start). `false` if it couldn't be written, or there's no file (tests).

**Unity:** `PlayerPrefs.Save` · **Unreal:** `UGameUserSettings::SaveSettings`

### settings.reset_to_defaults

**Syntax**
```rust
ctx.settings().reset_to_defaults()
```
Chooses the project's defaults again, for a "Defaults" button; then
[`apply`](#settingsapply).

**Unity:** none (your own defaults) · **Unreal:** `UGameUserSettings::SetToDefaults`

---

## ecs

**Syntax**
```rust
ctx.ecs // &mut World
```
The whole Bevy world, for anything this page doesn't cover yet. Code that needs
it often is a sign a function is missing here: add it to the engine (see
[RULES.md](../RULES.md), rule 2).

**Unity / Unreal:** `GetWorld()`
