# C++

Game code in C++, with the engine staying Rust (rule 11), written like Unreal C++
(rule 16): a class inherits from the engine's (`nos::Actor`, `nos::Pawn`,
`nos::Character`), overrides its events (`on_begin`, `on_tick`, `on_event`,
`on_end`) and calls the engine through its own members, grouped by system:
`transform.location()`, `tags.has(door, "Open")`, `world.despawn(thing)`. The
groups and functions have the same names as the Rust ones on the
[ActorContext](ActorContext.md) page, which explains each in full. Include one header:

```cpp
#include <nos/actor.hpp>   // crates/nos_engine/include/nos/actor.hpp
```

The test level's classes are all C++: `test_level/src/Door.h`, `Door.cpp` and so on.
They're the best examples.

## A class

```cpp
// Lamp.h
#pragma once
#include <nos/actor.hpp>

/// Buzzes when the player is near.
class Lamp : public nos::Actor {
public:
    /// How far away it starts buzzing.
    float range = 4.0f;
    /// Its buzz.
    std::string buzz_sound;

    // Shown in Details, saved with the level; the /// comments above are their
    // tooltips (the engine's header tool reads them as the game builds).
    static void fields(nos::Fields<Lamp>& f) {
        f.add("range", &Lamp::range).units(nos::Unit::Metres).clamp_min(0);
        f.add("buzz_sound", &Lamp::buzz_sound).asset(nos::AssetKind::Sound);
    }

    void on_tick(float dt) override;

private:
    bool buzzing = false;   // not in `fields`: only while playing
};
```

```cpp
// Lamp.cpp
#include "Lamp.h"

void Lamp::on_tick(float) {
    bool near = transform.distance_to(world.player_pawn()) < range;
    if (near && !buzzing) sound.play(buzz_sound);
    buzzing = near;
}
```

Then add it to the list in `Game.cpp` and rebuild:

```cpp
NOS_GAME_CLASSES(NOS_CLASS(Door), NOS_CLASS(Lamp))
```

It shows up in the editor under **Details > Actor class**, with its fields
(shown "Range" and "Buzz Sound", as Unreal shows a property's name), and each
field's `///` comment as its tooltip: see [Tooltips from comments](#tooltips-from-comments).

**Unity:** a `MonoBehaviour` · **Unreal:** a C++ class deriving from `AActor`

## Classes to build on

| C++ | What the engine adds to the object | Rust | Unreal |
|---|---|---|---|
| `nos::Actor` | nothing; every actor has the events `on_overlap_begin` and `on_overlap_end` for its collision volume | `impl Actor` | `AActor` |
| `nos::Pawn` | a `Pawn`: can be told where to go and look; adds the members `motion` and `sight` | `#[require(Pawn)]` | `APawn` (with its controller's `LineOfSightTo`) |
| `nos::Character` | a `Character` (and its `Pawn`): walks, collides, climbs steps; adds `nav`, `movement` and the event `on_move_done` | `#[require(Character)]` | `ACharacter` (with an `AAIController`'s moves) |

`class Stalker : public nos::Character`. See [Characters](Characters.md).

## Events

Override what the class needs; all are optional.

| C++ | Rust | Unreal |
|---|---|---|
| `void on_begin()` | `on_begin` | `BeginPlay` |
| `void on_tick(float dt)` | `on_tick` | `Tick(float DeltaSeconds)` |
| `void on_event(const std::string& name, nos::Entity from)` | `on_event` | custom events |
| `void on_end()` | `on_end` | `EndPlay` |
| `void on_move_done(nos::MoveEnd how)` (on `nos::Character`) | [`on_move_done`](Actor.md#on_move_done) | `AAIController::OnMoveCompleted` |
| `void on_overlap_begin(nos::Entity other)`, `void on_overlap_end(nos::Entity other)` | [`on_overlap_begin`](Actor.md#on_overlap_begin), [`on_overlap_end`](Actor.md#on_overlap_end) | `NotifyActorBeginOverlap`, `NotifyActorEndOverlap` |
| none: give a button a function with `widgets.on_clicked(button, [this] { ... })` | the same, `ctx.widgets().on_clicked(button, Self::pressed)` | `UButton::OnClicked.AddDynamic` |
| none: give a check box, slider or text box a function with `widgets.on_check_changed(box, [this](bool on) { ... })`, `on_value_changed`, `on_text_changed`, `on_text_committed` | the same, `ctx.widgets().on_check_changed(box, Self::ticked)` | `OnCheckStateChanged`, `OnValueChanged`, `OnTextChanged`, `OnTextCommitted` |
| `static constexpr bool ticks = false;` | `const TICKS: bool = false;` | `bCanEverTick = false` |

### Fields

`static void fields(nos::Fields<T>& f)` lists what Details shows and the level
saves: `f.add("name", &T::member)`. A field is a `float`, `int`, `bool`,
`std::string` or `nos::Entity` (another object of the level, chosen with an object
picker: `f.add("door", &Keypad::door, "Door")` takes only an object whose class is
`Door`; see [Objects](Actor.md#objects)), or an array of one of them:
`std::vector<float>`, `std::vector<int>`, `std::vector<bool>`,
`std::vector<std::string>`, `std::vector<nos::Entity>`, shown in
Details as Unreal shows a `TArray` (**N Array elements**, **+**, a bin, a row per
element with Insert / Delete / Duplicate and a handle to drag it; see
[Arrays](Actor.md#arrays)). Use the same name as the member, in `snake_case`, so
levels made with Rust classes still fit.

`f.add(...)` gives the field's `nos::FieldInfo&`, which says more about it for
Details, as Unreal's `UPROPERTY` meta; its setters chain (see
[Field settings](Actor.md#field-settings)):

| C++ | Rust | Unreal |
|---|---|---|
| `.tooltip("How far it lights.")`; without it, the `///` comment above the member ([Tooltips from comments](#tooltips-from-comments)) | `.tooltip(...)`; without it, the `///` comment ([ClassFields](Actor.md#classfields)) | `ToolTip`; the comment above the `UPROPERTY` |
| `.display_name("Hinge Offset")`: shown instead of the name made from the field's (`signed_by` is shown "Signed By"); the level still saves `signed_by` | `.display_name(...)` | `DisplayName` |
| `.units(nos::Unit::Metres)` (`Degrees`, `Radians`, `Seconds`, `Kilograms`, `MetresPerSecond`, `DegreesPerSecond`, `Percent`, `Pixels`) | `.units(Unit::Metres)` | `Units` |
| `.clamp_min(0)`, `.clamp_max(20)` | the same | `ClampMin`, `ClampMax` |
| `.edit_condition("lit")` (`"!lit"`: while it's false), `.edit_condition_hides()` | the same | `EditCondition`, `EditConditionHides` |
| `.asset(nos::AssetKind::Sound)` (`Texture`, `Video`, `Model`): an asset picker for a `std::string` or `std::vector<std::string>` | `.asset(AssetKind::Sound)` | `TSoftObjectPtr<USoundBase>` |

Texts given to `tooltip`, `display_name` and `edit_condition`, like a field's
name, must be string literals (or live as long as the program): the engine keeps
the pointers. A text
field is a plain text box unless it says it names an asset, whatever its name.

```cpp
class Notice : public nos::Actor {
public:
    /// In red, over a line.
    std::string title = "NOTICE";
    /// A row each; an empty one for a gap.
    std::vector<std::string> lines;
    /// At the bottom right.
    std::string signed_by;  // shown "Signed By"
    static void fields(nos::Fields<Notice>& f) {
        f.add("title", &Notice::title);
        f.add("lines", &Notice::lines);
        f.add("signed_by", &Notice::signed_by);
    }
};

class Spotlight : public nos::Actor {
public:
    /// Turns to follow the player.
    bool follows_player = false;
    float follow_speed = 2.0f;
    static void fields(nos::Fields<Spotlight>& f) {
        f.add("follows_player", &Spotlight::follows_player);
        f.add("follow_speed", &Spotlight::follow_speed)
            .tooltip("How quickly it turns after the player.")  // said here: no comment needed
            .display_name("Turn Speed")                         // not "Follow Speed"
            .units(nos::Unit::DegreesPerSecond)
            .clamp_min(0)
            .edit_condition("follows_player");  // greyed out while it doesn't follow
    }
};

class Keypad : public nos::Actor {
public:
    nos::Entity door;  // the object itself as it begins; false if there's none
    static void fields(nos::Fields<Keypad>& f) {
        f.add("door", &Keypad::door, "Door");  // only a Door
    }
    void unlock() {
        if (door) events.send(door, "unlock");
    }
};
```

The level saves an object field as the object's name; the engine finds the object
when the actor is created, so the field is that object, or none if the level has
no object of that name and class (a warning says so).

**Unreal:** `UPROPERTY(EditAnywhere)`, `UPROPERTY(EditAnywhere) TArray<FString>`,
`UPROPERTY(EditAnywhere) TObjectPtr<ADoor>`,
`UPROPERTY(EditAnywhere, meta = (ToolTip = "...", DisplayName = "Turn Speed", Units = "m", ClampMin = 0, EditCondition = "bFollowsPlayer"))`

### Tooltips from comments

**Syntax**
```rust
// build.rs (Rust), with nos_header_tool as a [build-dependency]
let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
let headers = nos_header_tool::headers_in("src").unwrap();   // the game's .h / .hpp files
nos_header_tool::write_field_comments(&headers, &out).unwrap(); // writes nos_field_comments.h there
build.include(&out);                                          // the cc::Build of the classes
```
```cpp
// Game.cpp, before NOS_GAME_CLASSES
#include "nos_field_comments.h"
```
The engine's header tool (`crates/nos_header_tool`, no dependencies) reads the
`///` comments above the fields of a game's class headers as it builds, and
writes them into `nos_field_comments.h`; `NOS_CLASS` then gives each comment to
the engine as its field's tooltip, where `f.add(...)` gives none
(`.tooltip(...)` wins; `.tooltip("")` for none at all). So the comment a class
already has for its readers is what Details shows, said once:

```cpp
class Door : public nos::Actor {
public:
    /// Degrees it opens.
    float angle = 95.0f;
    float speed = 140.0f;  ///< Degrees per second (a comment after it, on its line).
    /** Where the hinge is, in metres to the side of the object's position. */
    float hinge = 0.5f;
    static void fields(nos::Fields<Door>& f) {
        f.add("angle", &Door::angle).units(nos::Unit::Degrees);  // tooltip "Degrees it opens."
        f.add("speed", &Door::speed);
        f.add("hinge", &Door::hinge);
    }
};
```

What it reads: `///` lines right above a field (lines in a row make one tooltip,
joined with spaces; an empty `///` line starts a new line in it), a `/** */`
block, or `///<` after the field on its line; fields declared together
(`float a, b;`) share it. A plain `//` or `/* */` comment isn't read, nor
comments above functions, types, `static` and `using` lines. The comment is
found by the class's name (with its namespaces, as `NOS_CLASS` names it) and the
member's: a field `f.add` names otherwise than its member (`f.add("start",
&Camcorder::start_time)`) gets the member's comment when the `f.add` is in the
header too. It reads the text without compiling it: a field made by a macro, or
inside `#if`, isn't seen; `fields` written in the `.cpp` only finds fields named
as their members; a field of a base class gets no comment. A game that doesn't
run it (or doesn't include the header) simply has no tooltips from comments.
The Apartment's `build.rs` runs it on `test_level/src/*.h`; every Apartment
field's tooltip is its comment.

**Unity:** none (`[Tooltip("...")]` only) · **Unreal:** UnrealHeaderTool, which
reads the comment above each `UPROPERTY` into its `ToolTip` metadata

Underneath (only for writing the class tables by hand): a field's `NosField::kind`
is `NOS_FLOAT`, `NOS_INT`, `NOS_BOOL`, `NOS_TEXT`, `NOS_OBJECT`, or `NOS_ARRAY`
added to one of them (`NOS_ARRAY | NOS_FLOAT`); `NosField::object_class` is the
class an object field takes (NULL for any). An array's `NosValue` has its `count`
elements at `items`, each a `NosValue` of the element's kind; an object's is
`entity` (0 for none), with its name in `text` when the engine sets it. What
`FieldInfo` sets is in the rest of `NosField`: `tooltip`, `units` (`NOS_UNIT_*`),
`asset` (`NOS_ASSET_*`), `flags` (`NOS_FIELD_CLAMP_MIN`, `NOS_FIELD_CLAMP_MAX`,
`NOS_FIELD_EDIT_CONDITION_HIDES`), `clamp_min`, `clamp_max`, `edit_condition`
and `display_name`, each NULL or 0 for nothing said (`NOS_API_VERSION` 26). The
header tool's comments reach `NOS_CLASS` as `nos::FieldComments` (`class_name`,
`field`, `text` each), from the `nos::game_field_comments(int)` the header it
writes gives; `actor.hpp`'s own `game_field_comments(long)` gives none.

## The members

Every `nos::Actor` has these, `protected`, so its own functions use them. They
only work inside its events (anywhere else they throw, and the exception is
logged); don't call them from the constructor.

| C++ | What it does |
|---|---|
| `self` | this actor's object (`nos::Entity`) |
| `input.is_down("E")`, `input.just_pressed("1")` | keys by the name on them: `"A"`–`"Z"`, `"0"`–`"9"`, `"Space"`, `"Enter"`, `"Escape"`, `"Tab"`, `"Backspace"`, `"Shift"`, `"Ctrl"`, `"Alt"`, `"RightShift"`, `"RightCtrl"`, `"RightAlt"`, `"Up"`, `"Down"`, `"Left"`, `"Right"`, `"F1"`–`"F12"`, and any other key by Bevy's `KeyCode` name (`"Comma"`, `"Delete"`, `"PageUp"`, `"Numpad1"`, `"F13"`; also `"KeyE"`, `"ArrowUp"`): every name `input.keys_just_pressed` and `keys_for_action` give |
| `input.set_mode(nos::InputMode::Widgets)`, `input.mode()`, `input.set_mouse_cursor_visible(true)`, `input.is_mouse_cursor_visible()`, `input.release_held_keys()` | who gets the mouse and keys (`Game`, `GameAndWidgets`, `Widgets`), the cursor while the mouse is free, held keys up until pressed again. See [set_mode](ActorContext.md#inputset_mode) |
| `input.bind_key("Game", "Use", "E")`, `input.bind_key("Game", "Move", "W", {0, 0, -1})`, `input.unbind_key(context, action, key)`, `input.unbind_action(context, action)` | binds a key (by name, or `"MouseLeft"`, `"MouseRight"`, `"MouseMiddle"`, or the mouse's movement `"MouseX"`, `"MouseY"`, `"MouseXY"`) to an input action in a mapping context, giving the value while held (`{1, 0, 0}` if left out; a mouse axis gives it times how far it moved, `"MouseXY"` x and y each, so give it `{s, s, 0}`); false for a key it doesn't know; takes keys off. See [bind_key](ActorContext.md#inputbind_key) |
| `input.add_context("Game", 0)`, `input.add_context("Menu", 1, false)`, `input.remove_context(context)`, `input.has_context(context)` | a mapping context on, with a priority (0 if left out; its keys aren't lower ones') and whether a key held now waits to be pressed again before it counts there (`true` if left out), or off. See [add_context](ActorContext.md#inputadd_context) |
| `input.action_value("Move")` (`nos::Vec3`), `input.is_action_down("Use")`, `input.action_started("Use")`, `input.action_completed("Use")`, `input.keys_for_action("Use")` (`std::vector<std::string>`) | the action this frame: its held keys' values added up, held, went down, went up; the names of its keys now. See [action_value](ActorContext.md#inputaction_value) |
| `input.binding_value("Player", "Move", "W")` (`std::optional<nos::Vec3>`) | what a key gives an action in a context (the value it was bound with), none if it isn't bound there: to rebind one key keeping its value. See [binding_value](ActorContext.md#inputbinding_value) |
| `input.set_mouse_captured(false)`, `input.is_mouse_captured()` | takes the mouse for the game or frees it (the cursor shows), only in `InputMode::Game`; the engine does it for no key itself. See [set_mouse_captured](ActorContext.md#inputset_mouse_captured) |
| `input.keys_just_pressed()` (`std::vector<std::string>`) | the names of the keys and mouse buttons that went down this frame, keys first, also in `InputMode::Widgets` (for a menu), none while a text box has the keys. See [keys_just_pressed](ActorContext.md#inputkeys_just_pressed) |
| `events.send(e, "name")` | `on_event` of another actor, next frame |
| `sound.play(sound)` | a sound file or folder, once, here; gives the voice |
| `sound.start(e)`, `sound.fade_out(e, seconds)` | a sound placed in the level, or a voice |
| `widgets.create_on_screen(z_order)` | a new root over the player's view (z order 0 if left out), to add elements to; gives its handle (`nos::Entity`). See [widgets](ActorContext.md#widgets) |
| `widgets.create_on_panel(panel)`, `widgets.create_on_camera(camera)` | a new root on a Panel placed in the level (sizes in its own pixels), or over a placed Security Camera's picture; false if it isn't one. See [create_on_panel](ActorContext.md#widgetscreate_on_panel) |
| `widgets.aim_pointer(start, end)`, `widgets.aim_pointer(start, end, {a, b})`, `widgets.press_pointer()`, `widgets.release_pointer()` | the pointer for panels: aimed along the line for this frame, leaving out this actor (and `a`, `b`), gives the Panel it's on; its button down and up like the mouse's. See [aim_pointer](ActorContext.md#widgetsaim_pointer) |
| `widgets.add(parent, nos::WidgetType::Text, "Prompt")` | a new element in `parent`: `Canvas`, `Row`, `Column`, `Overlay`, `Grid`, `ScrollBox`, `Text`, `Image`, `Box`, `Button`, `ProgressBar`, `Spacer`, `CheckBox`, `Slider`, `TextBox`; false if `parent` can't hold one |
| `widgets.remove(e)`, `widgets.find(under, "Name")` | takes an element away with what's in it; an element by name |
| `widgets.set_text(e, text)`, `widgets.set_font(e, "fonts/x.ttf", 22.0f)`, `widgets.set_shadow(e, 2.0f, 2.0f)` | a text's words, font and size (`""` for the engine's own; size 0 or left out keeps it), shadow (80% black if no colour is given) |
| `widgets.set_visible(e, false)`, `widgets.set_colour(e, nos::Colour{1, 0, 0, 0.5f})`, `widgets.set_image(e, path)`, `widgets.set_progress(e, 0.5f)` | shown or not, colour (`nos::Colour`, sRGB, alpha 1 if left out), picture, a bar's fill |
| `widgets.set_anchor(e, nos::Anchor::Centre)`, `widgets.set_position(e, x, y)`, `widgets.set_size(e, w, h)` | in a canvas: placed from that point, moved by `x`, `y` design pixels; its size (0 for as big as what it holds) |
| `widgets.set_alignment(e, nos::Align::Centre, nos::Align::Fill)`, `widgets.set_padding(e, l, t, r, b)`, `widgets.set_gap(e, across, down)`, `widgets.set_columns(e, 3)` | in a row, column, grid, overlay, box or button; room inside it; room between its elements; a grid's columns |
| `widgets.on_clicked(button, [this] { close(); })` | calls the function each time the button is clicked; another replaces it, `widgets.on_clicked(button, {})` stops it |
| `widgets.set_outline(e, 1.0f, colour)`, `widgets.set_edge(e, 2.0f, colour)`, `widgets.set_corners(e, 4.0f)`, `widgets.set_button_colours(b, normal, hovered, pressed)` | a text's outline (size 0 takes it away; 1 pixel of black if left out); the edge of a box, button, check box or text box; round corners; a button's three colours. See [set_outline](ActorContext.md#widgetsset_outline) |
| `widgets.set_checked(c, true)`, `widgets.is_checked(c)`, `widgets.set_value(s, 0.5f)`, `widgets.value(s)`, `widgets.set_range(s, 0, 10, 1)`, `widgets.set_hint(t, "Name")`, `widgets.set_max_length(t, 10)`, `widgets.text(e)` (`std::string`) | a check box's tick, a slider's value and range (step 0 if left out), a text box's hint and longest; what a text or text box says. See [controls](ActorContext.md#widgetsset_checked-is_checked) |
| `widgets.is_hovered(e)` | whether the mouse is over an element now (its box, shown, on its widget's picture; any element, also where another covers it): to tell a click on a menu from one outside it. See [is_hovered](ActorContext.md#widgetsis_hovered) |
| `widgets.on_check_changed(c, [this](bool on) { ... })`, `widgets.on_value_changed(s, [this](float v) { ... })`, `widgets.on_text_changed(t, [this](const std::string& text) { ... })`, `widgets.on_text_committed(t, [this](const std::string& text, nos::TextCommit how) { ... })` | called when the player changes it (not when code does); done with a text box: `nos::TextCommit::Enter`, `FocusLost`, `Escape`; a function for the wrong kind of control is refused; `{}` stops it. While a text box is typed in, `input` reads no keys |
| `widgets.set_opacity(e, 0.5f)`, `widgets.set_translation(e, {x, y})`, `widgets.play_blink(e, 1.0f, 0.6f)`, `widgets.play_fade(e, 1, 0, 2.0f, nos::Ease::Out)`, `widgets.play_move(e, {0, 0}, {0, 40}, 1.0f)`, `widgets.stop_animations(e)`, `widgets.is_animating(e)` | how solid, moved, blinking, fading and moving over time, changed where it's drawn (`nos::Ease`: `Linear` if left out, `In`, `Out`, `InOut`; `nos::Vec2`). See [set_opacity](ActorContext.md#widgetsset_opacity-set_translation) |
| `transform.get()`, `transform.set(t)`, `transform.location()` | this actor |
| `transform.get_of(e)`, `transform.set_of(e, t)`, `transform.location_of(e)` | another object: `std::optional`, `false` if it's gone |
| `transform.distance_to(e)` | metres to another object |
| `transform.bounds_of(e)` | the box its meshes fill: `std::optional<nos::Bounds>` |
| `transform.attach(child, parent, offset)`, `transform.detach(child)` | moves and turns `child` with `parent`, until detached or Stop |
| `transform.set_attach_lag(child, 0.0f, 14.0f)` | an attached `child` catches up with its place (location speed, rotation speed; 0 at once), worked out after the view moves (Unreal `USpringArmComponent::CameraLagSpeed` / `CameraRotationLagSpeed`). See [set_attach_lag](ActorContext.md#transformset_attach_lag) |
| `world.delta_seconds()`, `world.time_seconds()` | seconds since the last frame / since Play started |
| `world.find("Name")`, `world.player_pawn()` | another object, by its Outliner name; the player's character |
| `world.despawn(e)` | removes an object until Play stops |
| `world.first_with_tag("Candle")`, `world.all_with_tag("Candle")` | the first object with the tag, or all of them (`std::vector<nos::Entity>`), in the Outliner's order |
| `tags.has(e, "Item.Key")` | it has the tag, or one under it (`Item.Key.Red`) |
| `tags.count(e)`, `tags.at(e, i)`, `tags.all(e)` | its tags, one at a time or as a `std::vector<std::string>`; `at` past the end gives `""`, as does a tag left empty in Details, so count tells them apart |
| `tags.add(e, "Open")`, `tags.remove(e, "Open")` | changes its tags until Play stops |
| `physics.cast_ray(start, end)`, `physics.cast_ray(start, end, {a, b})` | the first solid thing on the line, leaving out this actor (and `a`, `b`): `std::optional<nos::Hit>`. What the player looks at: from `camera.view_point()` along its `forward()` |
| `physics.overlap_box(center, half_size)`, `physics.overlap_box(center, half_size, rotation, {a, b})` | the solid objects in a box, nearest first, leaving out this actor (and `a`, `b`) |
| `physics.set_collision_enabled(e, false)` | walked through and missed by rays, until Play stops |
| `physics.set_volume(e, nos::CollisionVolume::cuboid({1, 1, 1}).at({0, 1, 0}))`, `physics.remove_volume(e)` | gives `e` a [collision volume](ActorContext.md#collisionvolume) (or takes it away) until Play stops; its class gets `on_overlap_begin` / `on_overlap_end` (Unreal: adding a `UBoxComponent`, `DestroyComponent`) |
| `physics.overlapping()`, `physics.overlapping_of(e)`, `physics.is_overlapping(other)` | what is in this actor's (or `e`'s) volume, in the order it came in: `std::vector<nos::Entity>`; whether `other` is (Unreal: `GetOverlappingActors`, `IsOverlappingActor`) |
| `camera.view_point()` | where the player's view is and the way it faces (`.forward()`) |
| `camera.object()` | the player's camera, to attach things to |
| `camera.arm_object()` | the root of the arm the view is on: at the player's eyes, turned where they look, in first and third person; to attach things that should come from the player, such as a flashlight (Unreal: the character's `USpringArmComponent` itself). See [arm_object](ActorContext.md#cameraarm_object) |
| `camera.set_arm_length(4.5f)`, `camera.arm_length()` | how far behind the player's eyes the view is, in metres: 0 is first person (Unreal `USpringArmComponent::TargetArmLength`) |
| `camera.set_view_pitch_limits(-1.45f, 1.45f)`, `camera.view_pitch_min()`, `camera.view_pitch_max()` | how far down and up the player can look, in radians (Unreal `APlayerCameraManager::ViewPitchMin` / `ViewPitchMax`) |
| `light.add_spot_light(e)` | gives `e` a spot light drawn per pixel along its -Z until Play stops; `false` if it's gone or a light already (Unreal `AddComponentByClass` with a `USpotLightComponent`). See [light](ActorContext.md#light) |
| `light.set_visible(e, false)`, `light.is_visible(e)` | a light off or on again, keeping its settings (Unreal `SetVisibility`) |
| `light.set_intensity(e, 1.8f)`, `light.intensity(e)`, `light.set_colour(e, nos::Colour(1, 0.95f, 0.82f))`, `light.colour(e)`, `light.set_range(e, 14.0f)`, `light.range(e)`, `light.set_cone_angle(e, 24.0f)`, `light.cone_angle(e)` | any light's settings, placed or added, until Play stops; the setters give `false` if it isn't a light (the cone: a spot light), the getters 0 or transparent black (Unreal `SetIntensity`, `SetLightColor`, `SetAttenuationRadius`, `SetOuterConeAngle`) |
| `screen.set_draw_mode(nos::DrawMode::Wireframe)`, `screen.draw_mode()` | how surfaces are drawn, until Play stops |
| `screen.set_show_flag(nos::ShowFlag::Fog, false)`, `screen.show_flag(flag)` | fog, sky or particles drawn or not, until Play stops |
| `log.info(text)`, `log.warning(text)`, `log.error(text)` | a message in the log, with the actor's name |
| `rendering.was_drawn()`, `rendering.was_drawn(within)` | a 3D camera drew this actor in the last `within` seconds (0.2 if left out); behind a wall in the view still counts |
| `rendering.was_drawn_of(e)`, `rendering.was_drawn_of(e, within)` | the same for another object; `false` if it's gone |
| `timers.after(seconds, [this] { close(); })` | calls the function once, `seconds` from now (0: next frame); gives a `nos::TimerHandle` |
| `timers.every(seconds, function)` | calls it every `seconds` until cancelled, at most once a frame; no handle (false) for 0 or less |
| `timers.cancel(handle)`, `timers.is_active(handle)`, `timers.remaining(handle)` | stops it; whether it will still call; seconds until it does (`std::optional<float>`). An actor's timers go when it's removed or Play stops |
| `settings.set_screen_resolution({1920, 1080})`, `settings.screen_resolution()` | the player's screen size in pixels (a window's inside, or full screen's mode) |
| `settings.desktop_resolution()`, `settings.supported_resolutions()` | the main monitor's own size; the sizes it can be switched to (`std::vector<nos::UVec2>`), smallest first |
| `settings.set_window_mode(nos::WindowMode::Borderless)`, `settings.window_mode()` | a window, borderless or full screen |
| `settings.set_frame_rate_limit(60.0f)`, `settings.set_vsync_enabled(false)`, `settings.set_render_scale(0.4f)` | and their getters `frame_rate_limit()`, `vsync_enabled()`, `render_scale()` |
| `settings.apply()`, `settings.save()`, `settings.reset_to_defaults()` | uses what's chosen and saves it for the player; saves only; chooses the project's defaults again (Unreal `UGameUserSettings`) |

`nos::Pawn` adds, and `nos::Character` has too:

| C++ | What it does |
|---|---|
| `motion.add_input(direction)`, `motion.add_input(direction, 0.5f)` | moves this frame that way, at full (or part) speed; call it every frame |
| `motion.control_rotation()` | where it looks, a `nos::Quat`: `look * nos::Vec3(0, 0, -1)` is ahead (Unreal `GetControlRotation`) |
| `motion.add_yaw_input(0.01f)`, `motion.add_pitch_input(0.01f)` | turns where it looks right / up by radians (less than 0: left / down), the pitch within the view pitch limits; from an action bound to `"MouseXY"` (Unreal `AddControllerYawInput` / `AddControllerPitchInput`) |
| `sight.has_line_to(e)` | nothing solid between its eyes and `e`'s eyes (or else `e`'s middle), leaving out the two; whichever way it faces |
| `sight.has_line_from(place, e)` | the same from `place`, such as `camera.view_point().translation` |

`nos::Character` adds:

| C++ | What it does |
|---|---|
| `nav.move_to(place, within)`, `nav.move_to_object(e, within)` | goes there (following `e`) until within `within` metres; gives `nos::MoveResult::Done`, `AtGoal` or `Failed`, then `on_move_done` says how it ended |
| `nav.stop()` | stops the move: `on_move_done(nos::MoveEnd::Stopped)` |
| `movement.max_walk_speed()`, `movement.set_max_walk_speed(speed)` | its walking speed, metres per second |
| `movement.max_walk_speed_of(e)`, `movement.set_max_walk_speed_of(e, speed)` | another character's (the player's); 0, or `false`, if `e` isn't one |
| `movement.jump()`, `movement.stop_jumping()` | jumps this frame if standing; takes back a jump not made yet (Unreal `ACharacter::Jump`, `StopJumping`) |
| `movement.set_orient_to_movement(true)`, `movement.orient_to_movement()` | turns to face the way it walks; off, faces the way it looks (Unreal `bOrientRotationToMovement`) |

**Not in C++ yet** ([roadmap/CPP.md](../roadmap/CPP.md) step 2): `world.spawn`,
`sound.play_with`, `screen.set_vhs`, the other widget functions, and
`components.get` / `get_mut` for other components.

## Old names

Before rule 16, every function was called on a `nos::Context& ctx` given to each
event (`ActorContext` in Rust). Each was checked against the Unreal C++ function
for the same job:

| Old | Now | Unreal |
|---|---|---|
| `begin_play(ctx)` | `on_begin()` | `AActor::BeginPlay` |
| `tick(ctx)` | `on_tick(dt)` | `AActor::Tick(DeltaSeconds)` |
| `end_play(ctx)` | `on_end()` | `AActor::EndPlay` |
| `on_event(ctx, event, from)` | `on_event(name, from)` | none (custom events, interfaces) |
| `nos::Context& ctx` | the class's own members | `AActor`'s own functions |
| `ctx.entity()` | `self` (Rust `ctx.me()`) | `this` |
| `ctx.dt()` | `on_tick`'s `dt`, `world.delta_seconds()` | `UWorld::GetDeltaSeconds` |
| `ctx.time()` (since the program started) | `world.time_seconds()` (since Play started) | `UWorld::GetTimeSeconds` |
| `ctx.key_pressed(k)` | `input.is_down(k)` | `APlayerController::IsInputKeyDown` |
| `ctx.key_just_pressed(k)` | `input.just_pressed(k)` | `APlayerController::WasInputKeyJustPressed` |
| `ctx.send(e, event)` | `events.send(e, name)` | none (interface or custom event call) |
| `ctx.play_sound(s)` | `sound.play(s)` | `UGameplayStatics::SpawnSoundAttached` |
| `ctx.play_sound_with(s, place)` (Rust) | `sound.play_with(s, place)` | `UGameplayStatics::SpawnSoundAtLocation` |
| `ctx.start_sound(e)` | `sound.start(e)` | `UAudioComponent::Play` |
| `ctx.stop_sound(e, seconds)` | `sound.fade_out(e, seconds)` | `UAudioComponent::FadeOut` |
| `ctx.show_widget(path)`, `ctx.hide_widget(w)`, `ctx.set_text(w, part, text)` | none: widget files are gone (API 17); make the widget with `widgets.create_on_screen` and `widgets.add`, change it with `widgets.set_text(element, text)`, take it away with `widgets.remove` | `CreateWidget` + `AddToViewport`, `RemoveFromParent`, `UTextBlock::SetText` |
| `ctx.transform()`, `ctx.set_transform(t)` | `transform.get()`, `transform.set(t)` | `AActor::GetActorTransform`, `SetActorTransform` |
| `ctx.position()` | `transform.location()` | `AActor::GetActorLocation` |
| `ctx.transform_of(e)`, `ctx.set_transform_of(e, t)` | `transform.get_of(e)`, `transform.set_of(e, t)` | the same on the other actor |
| `ctx.position_of(e)` | `transform.location_of(e)` | `GetActorLocation` on the other actor |
| `ctx.distance_to(e)` | `transform.distance_to(e)` | `AActor::GetDistanceTo` |
| `ctx.bounds_of(e)` | `transform.bounds_of(e)` | `AActor::GetActorBounds` |
| `ctx.attach(child, parent, offset)` | `transform.attach(child, parent, offset)` | `AActor::AttachToActor` |
| `ctx.detach(child)` | `transform.detach(child)` | `AActor::DetachFromActor` |
| `ctx.find(name)` | `world.find(name)` | none (names are editor labels in Unreal) |
| `ctx.player()` | `world.player_pawn()` | `UGameplayStatics::GetPlayerPawn` |
| `ctx.spawn(data)` (Rust) | `world.spawn(data)` | `UWorld::SpawnActor` |
| `ctx.destroy(e)` | `world.despawn(e)` | `AActor::Destroy` |
| `ctx.find_tagged(tag)` | `world.first_with_tag(tag)` | the first of `GetAllActorsWithTag` |
| `ctx.find_all_tagged(tag)` | `world.all_with_tag(tag)` | `UGameplayStatics::GetAllActorsWithTag` |
| `ctx.has_tag(e, tag)` | `tags.has(e, tag)` | `AActor::ActorHasTag` |
| `ctx.tags_of(e)`, `tag_count`, `tag_of` | `tags.all(e)`, `tags.count(e)`, `tags.at(e, i)` | `AActor::Tags` |
| `ctx.add_tag(e, tag)`, `ctx.remove_tag(e, tag)` | `tags.add(e, tag)`, `tags.remove(e, tag)` | `Tags.AddUnique`, `Tags.Remove` |
| `ctx.get::<C>(e)`, `ctx.get_mut::<C>(e)` (Rust) | `components.get::<C>(e)`, `components.get_mut::<C>(e)` | `FindComponentByClass` |
| `ctx.world` (Rust) | `ctx.ecs` | `GetWorld()` |
| `ctx.overlap_box(...)` | `physics.overlap_box(...)` | `UKismetSystemLibrary::BoxOverlapActors` |
| `ctx.set_solid(e, on)` | `physics.set_collision_enabled(e, on)` | `AActor::SetActorEnableCollision` |
| `ctx.view_transform()` | `camera.view_point()` | `AController::GetPlayerViewPoint` |
| `ctx.view()` | `camera.object()` | the player's `UCameraComponent` |
| `ctx.set_draw_mode(m)`, `ctx.draw_mode()` | `screen.set_draw_mode(m)`, `screen.draw_mode()` | view modes (`viewmode`) |
| `ctx.set_show_flag(f, on)`, `ctx.show_flag(f)` | `screen.set_show_flag(f, on)`, `screen.show_flag(f)` | `FEngineShowFlags` (`show`) |
| `ctx.set_vhs(look)` (Rust) | `screen.set_vhs(look)` | a post-process material |
| `ctx.log`, `ctx.warn`, `ctx.error` | `log.info`, `log.warning`, `log.error` | `UE_LOG` Display, Warning, Error |
| `ctx.after(seconds, event)` (called the actor's own `on_event`) | `timers.after(seconds, fn)` calling a function of the class, giving a `TimerHandle`; `timers.every`, `timers.cancel(handle)`, `timers.is_active`, `timers.remaining` | `FTimerManager::SetTimer`, `ClearTimer`, `IsTimerActive`, `GetTimerRemaining` |
| `ctx.ray(from, direction, max)`, `ctx.ray_ignoring(..., ignore)` | `physics.cast_ray(start, end, ignore)` | `UWorld::LineTraceSingleByChannel` with `FCollisionQueryParams` |
| `ctx.look_ray(max)` | `camera.view_point()`, then `physics.cast_ray` along its `forward()` | `GetPlayerViewPoint` + `LineTraceSingleByChannel` |
| `ctx.walk(direction)` (kept walking until told otherwise) | `motion.add_input(direction, scale)` on `nos::Pawn`, for this frame only | `APawn::AddMovementInput` |
| `ctx.walk_to(point, stop_at)` (called every frame) | `nav.move_to(place, within)` / `nav.move_to_object(e, within)` on `nos::Character`, once, giving `MoveResult`; `nav.stop()`; the event `on_move_done(MoveEnd)` | `AAIController::MoveToLocation`, `MoveToActor`, `StopMovement`, `OnMoveCompleted` |
| `ctx.can_see(e)` | `sight.has_line_to(e)` on `nos::Pawn`, to its eyes or else its middle; `sight.has_line_from(place, e)` from elsewhere | `AController::LineOfSightTo(Other, ViewPoint)` |
| `ctx.seen_by_player()` (a guess from the player camera's view and a ray) | `rendering.was_drawn(within)` / `was_drawn_of(e, within)` on `nos::Actor`, from what the 3D cameras really drew; with `sight.has_line_to(player)` for "nothing in the way" | `AActor::WasRecentlyRendered(Tolerance)` |
| `ctx.walk_speed_of(e)`, `ctx.set_walk_speed_of(e, s)` | `movement.max_walk_speed_of(e)`, `movement.set_max_walk_speed_of(e, s)` on `nos::Character`; its own: `movement.max_walk_speed()`, `set_max_walk_speed(s)` | `UCharacterMovementComponent::MaxWalkSpeed` (`Other->GetCharacterMovement()` for another) |

## Types

| C++ | What it is |
|---|---|
| `nos::Entity` | any object. False if there is none: `if (nos::Entity door = world.find("Door")) { … }` |
| `nos::Hit` | what `physics.cast_ray` hit: `object`, `point`, `normal`, `distance`; its tags with `tags.has(hit.object, …)` |
| `nos::TimerHandle` | which timer, from `timers.after` / `every`; false if none (Unreal `FTimerHandle`) |
| `nos::DrawMode` | how surfaces are drawn: `Lit`, `Unlit`, `Wireframe`, `LitWireframe`, `LightingOnly`, `LightComplexity`, `Collision`, `VertexColors`, `BakedLighting` |
| `nos::ShowFlag` | `Fog`, `Sky`, `Particles` |
| `nos::MoveResult` | what `nav.move_to` gives: `Done`, `AtGoal`, `Failed` (Unreal `EPathFollowingRequestResult`) |
| `nos::MoveEnd` | how a move ended, for `on_move_done`: `Arrived`, `Blocked`, `Stopped` (Unreal `EPathFollowingResult`) |
| `nos::Bounds` | a box lined up with the world's axes: `center`, `half_size` |
| `nos::CollisionVolume` | a collision volume: `shape` (`nos::VolumeShape::Box`, `Sphere`, `Capsule`), `half_size`, `radius`, `half_height`, `offset`, `only_pawns`, `only_tag` (Static walls and floors never count); made with `cuboid(half_size)`, `sphere(radius)`, `capsule(radius, half_height)`, moved with `at(offset)` (Unreal `UBoxComponent`, `USphereComponent`, `UCapsuleComponent`) |
| `nos::UVec2` | a size in whole pixels, `x`, `y`, such as a screen resolution (Unreal `FIntPoint`) |
| `nos::WindowMode` | `Windowed`, `Borderless`, `Fullscreen` (Unreal `EWindowMode`) |
| `nos::InputMode` | `Game`, `GameAndWidgets`, `Widgets`: who gets the mouse and keys (Unreal `FInputModeGameOnly`, `FInputModeGameAndUI`, `FInputModeUIOnly`) |
| `std::optional<T>` | maybe nothing: `transform.location_of` gives `std::nullopt` if the object is gone |
| `nos::Vec3` | `x`, `y`, `z`; `+ - *`, `dot`, `cross`, `length`, `distance`, `normalized` |
| `nos::Quat` | a rotation: `from_rotation_y(radians)`, `inverse()`, `q * v` turns a point, `a * b` |
| `nos::Transform` | `translation`, `rotation`, `scale`, `forward()` |
| `nos::radians(deg)`, `nos::degrees(rad)` | angles |

Y is up and forward is -Z, as in Bevy and Blender's glTF export.

## How it works

The engine describes itself to C++ as a table of plain C functions (`NosApi` in
`include/nos/engine.h`, named `group_function`: `tags_has`, `world_find`), and
each class describes itself to the engine as another (`NosClass`), made for you
by `NOS_CLASS`. Before each event the engine hands the actor its link to the
engine, which its groups use; afterwards the link is emptied. A timer's function
stays on the C++ side (in the actor's `timers`): the engine only counts down its
handle and calls the class's `on_timer` with it. Only numbers, flat
structs and text cross between them, so calls cost a few nanoseconds. An
exception thrown in an event is caught and logged instead of crashing the editor;
a bad pointer can still crash it.

For now the test level compiles its C++ into its Rust binaries (`test_level/build.rs`,
with g++ on Linux and Visual Studio's compiler on Windows), after the header tool
has read its headers' field comments. Building a game as
its own DLL is [roadmap/CPP.md](../roadmap/CPP.md) step 3.
