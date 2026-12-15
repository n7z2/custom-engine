# Widget

Your game's own interface: a crosshair and "[E] Open", a camcorder's REC and clock,
a note on a wall, a keypad, a pause menu. Game code makes it element by element and
changes it while playing, in Rust or C++, with the
[`widgets`](ActorContext.md#widgets) group (`create_on_screen`, `add`, `set_text`,
`on_clicked`...; in C++ the same names, see [Cpp](Cpp.md)). There are no widget
files and no widget designer: like building UMG widgets in Unreal C++, the code is
the widget.

**Unity:** UI Toolkit, building `VisualElement`s from a script · **Unreal:** UMG
widgets built in C++ (`CreateWidget`, `ConstructWidget`, `AddChild`)

This page is about where widgets go, the units their sizes are in, the Panel placed
in the level, pressing a panel's buttons, and the Rust types under it all. Each
function is in [ActorContext, `widgets`](ActorContext.md#widgets).

## Where a widget goes, and its units

Every widget hangs from a **root**, made in one of three places. Sizes and positions
of everything in it ([`set_size`](ActorContext.md#widgetsset_size),
[`set_position`](ActorContext.md#widgetsset_position), font sizes, gaps, padding,
edges) are in that root's units:

| Root | Made with | Units |
|---|---|---|
| Over the player's view | [`create_on_screen(z_order)`](ActorContext.md#widgetscreate_on_screen) | **design pixels of a 480-line picture**, scaled to the screen's real height |
| Over a placed camera's picture | [`create_on_camera(camera)`](ActorContext.md#widgetscreate_on_camera) | **design pixels of a 480-line picture**, scaled to the camera's picture (144 lines at the normal sharpness) |
| On a Panel in the level | [`create_on_panel(panel)`](ActorContext.md#widgetscreate_on_panel) | **the panel's own pixels**: its Sharpness, 240 lines high unless changed |

So a 16-pixel text is a thirtieth of the screen's height at any resolution (at
1080 lines it's 36 real pixels), the same share of a camera's small picture, and a
fifteenth of a 240-line panel. On the screen widgets are drawn at the screen's own
size, sharp, whatever the render scale (`settings.set_render_scale` makes only the
3D picture's pixels big), as Unreal draws UMG whatever `r.ScreenPercentage` is. A
game that wants chunky widget pixels uses a pixel font and whole design pixels. A
panel's widgets are drawn into its picture, so they're as sharp as its Sharpness.

Everything made goes when Play stops. Roots made in `on_begin` show in Play only:
in the editor a panel or camera is blank until then, like a widget built in C++ in
Unreal's `BeginPlay`.

## The elements

What [`widgets.add`](ActorContext.md#widgetsadd) makes, its
[`WidgetType`](ActorContext.md#widgettype):

| `WidgetType` | What it is | Unreal |
|---|---|---|
| `Canvas` | Children placed freely, each by its anchor and position | `UCanvasPanel` |
| `Row`, `Column` | Children side by side, or one under the other | `UHorizontalBox`, `UVerticalBox` |
| `Overlay` | Children on top of each other, the last on top | `UOverlay` |
| `Grid` | Children in rows of `set_columns` cells | `UUniformGridPanel` |
| `ScrollBox` | A column the mouse wheel scrolls when it doesn't fit | `UScrollBox` |
| `Text` | Writing; never smoothed, which keeps the PS2 look | `UTextBlock` |
| `Image` | A picture from `assets/`, or a block of its colour | `UImage` |
| `Box` | A background, edge and corners behind what it holds | `UBorder` |
| `Button` | A box the mouse (or a panel's pointer) clicks | `UButton` |
| `ProgressBar` | A bar filled from the left | `UProgressBar` |
| `Spacer` | Empty room of its size | `USpacer` |
| `CheckBox`, `Slider`, `TextBox` | The controls the player changes | `UCheckBox`, `USlider`, `UEditableTextBox` |

Elements blink, fade and move with
[`play_blink`, `play_fade`, `play_move`](ActorContext.md#widgetsplay_blink-play_fade-play_move)
(Unreal's widget animations), changing what's drawn without building it again.

## The Panel, placed in the level

A flat panel in the world that game code draws widgets on: a sign, a notice, a
screen, a keypad. **Add > Things > Panel**, then set it up under **Details > Panel**;
put the class that fills it on the same object (**Details > Actor class**), which
calls [`widgets.create_on_panel`](ActorContext.md#widgetscreate_on_panel) on itself.

| Setting | Level file | What it does |
|---|---|---|
| Size | `size` | Metres across and high. It stands on the object's origin, facing forward (+Z) |
| Sharpness | `lines` | Pixels from top to bottom (240): the units of its widgets. Across follows from the size |
| Glows | `glow` | Full colour in the dark, like a screen. Off: lit by the room, like paper |

```ron
kind: Panel((size: (0.45, 0.6), lines: 240, glow: false)),
```

Parts its widgets leave clear are see-through.

**Unity:** a World Space canvas · **Unreal:** an actor with a Widget Component in
World space (its draw size)

### Pressing its buttons

The engine has no key of its own for this: game code aims a pointer at panels and
presses it ([`widgets.aim_pointer`, `press_pointer`, `release_pointer`](ActorContext.md#widgetsaim_pointer),
Unreal's Widget Interaction Component). The Apartment's `Hands` class aims it where
the player looks, as far as they reach (2.5 m), and **E** presses it: the controls
light up under the middle of the view, and E presses them like the mouse button,
calling the function given to [`widgets.on_clicked`](ActorContext.md#widgetson_clicked).
Something solid in front of a panel hides it; the wall it hangs on doesn't. A hidden
panel (Hidden in Game, or anything it's on hidden) isn't aimed at, as Unreal's hidden
widget components get no hits.

**Example** (C++, the Apartment's `Keypad`, shortened: its widget made on its own
panel, each key calling `press`)
```cpp
void Keypad::make_widget() {
    ps2::Entity root = widgets.create_on_panel(self);
    ps2::Entity keys = widgets.add(root, ps2::WidgetType::Grid, "Keys");
    widgets.set_columns(keys, 3);
    for (char key : std::string("123456789*0#")) {
        ps2::Entity button = widgets.add(keys, ps2::WidgetType::Button, std::string("Key") + key);
        widgets.on_clicked(button, [this, key] { press(key); });
    }
}
```

**Unity:** a world-space canvas's `GraphicRaycaster` with a custom pointer ·
**Unreal:** `UWidgetInteractionComponent`, `PressPointerKey`, `ReleasePointerKey`

## Over a security camera's picture

A Security Camera placed in the level shows on every TV tuned to it, and a root made
with [`widgets.create_on_camera`](ActorContext.md#widgetscreate_on_camera) shows on
them too: a label, a clock, a warning, drawn clean on top of the camera's VHS look.
Its sizes are the screen's design pixels, so on the camera's small picture they come
out at less than a third: the Apartment's `CctvOverlay` makes its "MOTION" 2.4 times
the size it would be on the screen.

**Unity:** a Screen Space - Camera canvas on a camera that renders to a texture ·
**Unreal:** a widget drawn into a scene capture's render target

## Older files

Level and prefab files from before widgets were made in code may still name widget
files: World Settings' `screen_widgets`, a Panel's `path` (or a Panel still called
`Widget((...))`) and a camera's `widget`. They load; those names are skipped, and
the level saves without them. Their widgets are made in the class on the object now.

## For Rust tools: ShownWidget and WidgetEvent

`Widget`, `Element`, `ElementKind`, `ShownWidget`, `WidgetEvent`, in
`use ps2_engine::widget::*`. Rust only, for tools and the engine itself; game code,
Rust or C++, uses the `widgets` group above.

A root made from code is gathered into a `Widget` (a tree of `Element`s, each with
its `ElementKind`, `Layout`, visibility, opacity and translation) and drawn with a
`ShownWidget` on the root's entity. A tool can draw a tree of its own the same way:

```rust
let clock = Element::new("Clock", ElementKind::Text(TextLook::new("03:14:07")))
    .with_layout(Layout::at(Anchor::BottomLeft, [16.0, -16.0]));
let root = Element::new("Root", ElementKind::Canvas).with_children([clock]);
commands.spawn(ShownWidget { widget: Widget { design_height: 480.0, root }, camera });
```

It's drawn over `camera`'s picture, sizes in pixels of a picture `design_height`
lines high, and built again when `widget` changes; despawn the entity to take it
away. Each element becomes a UI node with a `WidgetPart { name, path, element }`.

### WidgetEvent

What a control did, as a Bevy event (`EventReader<WidgetEvent>`). Code-made
controls also call the functions given to `on_clicked`, `on_check_changed`,
`on_value_changed`, `on_text_changed` and `on_text_committed`.

| Field | Type | What it is |
|---|---|---|
| `widget` | `Entity` | The entity with the `ShownWidget` (the root) |
| `part` | `String` | The control's name |
| `says` | `WidgetSays` | What happened (below) |
| `element` | `Option<Entity>` | The element game code made, if it was |

| `WidgetSays` | When |
|---|---|
| `Clicked` | A button was pressed and let go while the mouse was still on it |
| `Changed(WidgetValue)` | A check box was clicked, a slider moved, or a text box's writing changed |
| `Committed(String, TextCommit)` | A text box was done with: `TextCommit::Enter`, `FocusLost` (clicked off) or `Escape` (what's typed stays) |

`WidgetValue` is `Checked(bool)`, `Number(f32)` or `Text(String)`. Each control
also keeps its current value as a `WidgetValue` component.

**Unity:** `Button.onClick`, `Slider.onValueChanged` · **Unreal:** `OnClicked`,
`OnValueChanged`, `OnTextCommitted`

**Example**
```rust
fn keypad(mut events: EventReader<WidgetEvent>) {
    for event in events.read() {
        match (event.part.as_str(), &event.says) {
            ("Key1", WidgetSays::Clicked) => info!("1 pressed"),
            ("Code", WidgetSays::Committed(code, TextCommit::Enter)) if code == "1998" => info!("open the door"),
            _ => {}
        }
    }
}
```

## The mouse and keys

- **In a game** the picture fills the window, so the mouse points where it is on it.
  While the cursor is locked to look around, the mouse points at the middle of the
  picture, where the crosshair is. Who gets the mouse is the input mode
  ([`input.set_mode`](ActorContext.md#inputset_mode)).
- **In the editor**, controls answer the mouse in the viewport only while playing.
- Only the left button is used. The wheel scrolls the scroll box under the mouse.
- `WidgetPointer` is the resource that holds all this: the camera, the position in
  the picture's pixels, and the button and wheel this frame. A tool can set it itself.
  While the panel pointer is on a panel, it's there instead.
- `WidgetFocus(Option<Entity>)` is the text box being typed in (its drawn node).
  While it's `Some`, the keys are typing, so your own key controls may want to wait.
  A widget drawn again keeps it (it moves to the new node showing the same element);
  a box hidden, or on a hidden Panel object, loses it and says
  `Committed(text, FocusLost)`.
- A Rust system of your own that reads keys for the game (not through
  `input.is_down`, which already says no while typing) runs with
  `.run_if(not(widget::text_box_has_keys))`. In `Update` add
  `.after(WidgetSet::Controls)`, so the Enter or Escape that ended the typing is
  seen as the box's too (`KeysTaken`); in `PreUpdate`, `.after(WidgetSet::Focus)`,
  where the focus is kept right for the frame. A system that needs it inside takes
  `keys: TextBoxKeys` and asks `keys.taken()`. As Slate gives a focused editable
  text the keys before the game's input. The engine's own Esc (frees the
  mouse) and the editor's Esc (stops Play) do this; input actions already do. C++ classes don't
  need it: their `input` is already guarded.
