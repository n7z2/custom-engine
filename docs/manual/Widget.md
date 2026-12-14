# Widget

`Widget`, `Element`, `ElementKind`, `ShownWidget`, `WidgetEvent`, in `use ps2_engine::widget::*`

Your game's own interface, like a camcorder's REC and clock, a note, or a health bar.
It is made of building blocks and kept in a `.widget.ron` file in `assets/`.
Panels hold other elements and lay them out. The other elements show something.

**Unity:** a Canvas with UI elements, saved as a prefab · **Unreal:** a UMG Widget Blueprint

> **Going away (roadmap item 16):** game code now makes its widgets itself, element
> by element, in Rust and C++: see [`widgets`](ActorContext.md#widgets)
> (`create_on_screen`, `add`, `set_text`, `on_clicked`...). Widget files, the
> Widget Designer and this page's functions are removed once the Apartment no longer
> uses them.
>
> Make and change widgets in the editor's **Widget Designer**: double-click a widget
> in the Content Browser, or use **New widget** there.
>
> Coming next (see [roadmap/UI.md](../roadmap/UI.md)): for game code (Rust and C++)
> `widgets.show`, changing parts by name, and reading a control's value. Until then you show a widget from your own Bevy code with `ShownWidget`,
> and read what its controls do as `WidgetEvent`s. Those are Rust-only, for tools;
> C++ gets the `widgets` group's functions.

## A widget file

```ron
// assets/widgets/camcorder.widget.ron
(
    design_height: 480.0,
    root: (
        kind: Canvas,
        children: [
            (
                name: "Clock",
                kind: Text((text: "03:14:07", size: 18.0, shadow: Some((offset: (1.5, 1.5))))),
                layout: (anchor: BottomLeft, offset: (16.0, -16.0)),
            ),
            (
                name: "RecDot",
                kind: Border(background: (0.9, 0.08, 0.05, 1.0), corners: 6.0),
                layout: (anchor: TopRight, offset: (-16.0, 16.0), width: Px(12.0), height: Px(12.0)),
            ),
        ],
    ),
)
```

Anything you leave out takes its default. Sizes are in pixels of a picture
`design_height` lines high (480 by default). They grow and shrink with the real
picture, so the same widget reads on the player's view and on a small security camera.
Colours are `(red, green, blue, alpha)` from 0 to 1.

## Widget

| Field | Type | What it does |
|---|---|---|
| `design_height` | `f32` | The picture height that sizes are made for. 480 by default |
| `root` | `Element` | Always fills the picture. Usually a `Canvas` |
| `animations` | `Vec<WidgetAnimation>` | Parts that blink, fade or move (below) |

| Syntax | What it does |
|---|---|
| `Widget::load(path: &Path) -> Result<Widget, String>` | Reads a `.widget.ron` file |
| `Widget::from_ron(text: &str) -> Result<Widget, String>` | Reads the same text from a string |
| `widget.save(path: &Path) -> Result<(), String>` | Writes it to a file |

## Element

| Field | Type | What it does |
|---|---|---|
| `name` | `String` | Its name, so code can find it, such as `"Clock"` |
| `kind` | `ElementKind` | What it is (below) |
| `layout` | `Layout` | Where it goes and its size (below) |
| `visible` | `bool` | `true` by default |
| `opacity` | `f32` | How solid, with what's in it: 1 by default (`widgets.set_opacity` from code) |
| `translation` | `(f32, f32)` | Drawn moved this far from its place, in design pixels (`widgets.set_translation`) |
| `children` | `Vec<Element>` | What it holds |

`Element::new("Clock", kind)`, `.with_layout(layout)`, `.with_children([...])` build
one in code.

## ElementKind

| Kind | What it is | Unreal |
|---|---|---|
| `Canvas` | Children placed freely, each by its `anchor` and `offset` | `UCanvasPanel` |
| `HorizontalBox(gap: f32)` | Children side by side, `gap` pixels apart | `UHorizontalBox` |
| `VerticalBox(gap: f32)` | Children one under the other | `UVerticalBox` |
| `Overlay` | Children on top of each other, the last on top | `UOverlay` |
| `Text(TextLook)` | Writing. It can't hold children | `UTextBlock` |
| `Image(path, tint)` | A picture from `assets/`, tinted. With no path, a block of the tint's colour | `UImage` |
| `Border(background, edge, edge_width, corners)` | A box with a background, an edge and round corners. Its children sit on top of each other inside it | `UBorder` |
| `Spacer` | Empty space of its size | `USpacer` |
| `ProgressBar(value, fill, background)` | A bar filled from the left. `value` goes from 0 to 1 | `UProgressBar` |
| `Grid(columns: u16, gap: (f32, f32))` | Children in rows of `columns` cells of equal width, `gap` apart across and down. Children go in left to right, then onto the next row | `UUniformGridPanel` |
| `ScrollBox(gap: f32)` | Children one under the other. When they don't fit, the mouse wheel scrolls them. Give it a height. There is no scroll bar yet | `UScrollBox` |
| `Button(ButtonLook)` | Clicked with the mouse. It holds what it shows, such as text, on top of each other | `UButton` |
| `CheckBox(CheckBoxLook)` | A box that is ticked and unticked by clicking it | `UCheckBox` |
| `Slider(SliderLook)` | A value you choose by dragging a handle along a bar | `USlider` |
| `TextBox(TextBoxLook)` | One line you type in after clicking it. Enter sends it and Escape leaves it | `UEditableTextBox` |
| `Widget(path: String)` | Another widget file from `assets/`, filling this element: a "Battery" used in a "Camcorder". Give it a size, or its parts may have no room | A User Widget placed in another |

Check boxes, sliders, text boxes and `Widget` elements can't hold children. To give one a label, put
it in a `HorizontalBox` next to a `Text`.

### Control looks

Every field has a default, so `Button(())` is a plain grey button.

| Look | Field | Type | What it does |
|---|---|---|---|
| `ButtonLook` | `normal`, `hovered`, `pressed` | colour | The background when idle, when the mouse is over it, and while it's held down |
| | `edge`, `edge_width`, `corners` | colour, `f32`, `f32` | As for `Border` |
| `CheckBoxLook` | `checked` | `bool` | Ticked at first |
| | `size` | `f32` | The length of its side. 16 by default |
| | `background`, `mark`, `edge`, `edge_width` | colours, `f32` | The box, the tick and its edge |
| `SliderLook` | `value`, `min`, `max` | `f32` | Where it starts, and its range. 0 to 1 by default |
| | `step` | `f32` | Values go up in steps of this much. 0 allows any value |
| | `bar`, `fill`, `handle`, `handle_width` | colours, `f32` | The bar, the part of it up to the handle, and the handle |
| `TextBoxLook` | `text` | `TextLook` | What's written in it at first, and how the writing looks |
| | `hint` | `String` | Shown, dimmed, while it's empty: `"YOUR NAME"` |
| | `max_length` | `u32` | The most letters it takes. 0 means no limit |
| | `background`, `edge`, `edge_width` | colours, `f32` | The box |

A slider is 100 by 12 pixels and a text box is 120 pixels wide unless the layout
gives them a size.

### TextLook

| Field | Type | What it does |
|---|---|---|
| `text` | `String` | What it says |
| `size` | `f32` | Letter height in design pixels. 16 by default |
| `colour` | colour | White by default |
| `font` | `String` | A `.ttf` or `.otf` file in `assets/`, such as a pixel font. Empty means the engine's own font |
| `outline` | `Option<colour>` | An edge around the letters: `Some((0.0, 0.0, 0.0, 1.0))` |
| `outline_size` | `f32` | How thick the outline is, in design pixels (at least one pixel of the picture). 1 by default |
| `shadow` | `Option<Shadow>` | A copy behind it, moved by `offset`: `Some((offset: (1.0, 1.0), colour: (0.0, 0.0, 0.0, 0.8)))` |

Text is never smoothed, which keeps the PS2 look.

## Layout

| Field | Type | What it does |
|---|---|---|
| `anchor` | `Anchor` | In a canvas: the point it's placed from. `TopLeft`, `Top`, `TopRight`, `Left`, `Centre`, `Right`, `BottomLeft`, `Bottom`, `BottomRight`, or `Stretch` to cover the whole canvas. The element's own matching corner goes there |
| `offset` | `(f32, f32)` | In a canvas: moved from the anchor, x to the right and y down. From the bottom right corner, `(-16.0, -16.0)` moves it 16 pixels in from both edges |
| `width`, `height` | `Length` | `Content` (as big as what it holds, the default), `Px(f32)`, or `Fill` (all the room there is, shared with the other `Fill`s in a box) |
| `min`, `max` | `(f32, f32)` | The smallest and largest width and height. 0 means no limit |
| `padding` | `(f32, f32, f32, f32)` | Space inside the element's edges, around what it holds: left, top, right, bottom |
| `align_h`, `align_v` | `Align` | In a box, overlay or border: where it sits in its slot. `Start`, `Centre`, `End`, or `Fill` |

`Layout::at(Anchor::TopRight, [-16.0, 16.0])` and `Layout::sized(32.0, 14.0)` are
short ways to write a layout.

## Changing a widget's elements

An element is found by its **path**: its place among its parent's children at each
step down from the root. `[]` is the root, and `[2, 0]` is the first child of the
root's third child. The Widget Designer in the editor uses these same functions.

| Syntax | What it does |
|---|---|
| `widget.get(path: &[usize]) -> Option<&Element>` | The element at `path`. `get_mut` gives it to change |
| `widget.find(name: &str) -> Option<Vec<usize>>` | The path of the first element with that name, looking at parents before their children |
| `widget.insert(parent: &[usize], index: usize, element) -> Option<Vec<usize>>` | Puts `element` among `parent`'s children at `index` (or last, if `index` is past the end), and gives its path. `None` if that element can't hold children |
| `widget.remove(path: &[usize]) -> Option<Element>` | Takes the element out. The root can't be taken out |
| `widget.move_to(from, parent, index) -> Option<Vec<usize>>` | Moves an element into `parent` at `index`, counted as the children are before the move. Gives its new path. Changes nothing if it can't go there, such as into itself |
| `widget.unique_name(base: &str) -> String` | `base`, or `base2`, `base3`… whichever no element has yet |
| `kind.holds_children() -> bool` | False for text, check boxes, sliders and text boxes |
| `kind.label() -> &str` | Its name in the designer: `"Horizontal Box"` |
| `ElementKind::every_kind() -> Vec<ElementKind>` | One of each kind, with its defaults |

**Example**
```rust
let mut widget = Widget::load(&asset_root().join("widgets/options.widget.ron"))?;
if let Some(path) = widget.find("Back") {
    widget.remove(&path);
}
let quit = Element::new("Quit", ElementKind::Button(ButtonLook::default()));
widget.insert(&[], 0, quit);
```

## Widgets inside widgets

A `Widget(path: "widgets/battery.widget.ron")` element shows that file's widget
inside this one. The included widget's root fills the element, and its sizes count
in the outer widget's design pixels. Parts inside it are `WidgetPart`s like any
others, with paths that go through the element. A widget that would end up inside
itself is left out, with a warning.

| Syntax | What it does |
|---|---|
| `widget.includes() -> Vec<String>` | The paths of the widget files it shows directly |
| `widget.expanded(find: &mut impl FnMut(&str) -> Option<Widget>) -> Widget` | A copy with each `Widget` element holding the widget `find` gives for its path, and those holding theirs |
| `WidgetLibrary` | A resource holding the widget files read for this, each read again when its file changes. `library.get(path)` gives one; `library.insert(path, widget)` uses yours instead of the file |

**Example**
```rust
let camcorder = Widget::load(&asset_root().join("widgets/camcorder.widget.ron"))?;
let whole = camcorder.expanded(&mut |path| Widget::load(&asset_root().join(path)).ok());
assert!(whole.find("Cell3").is_some()); // from battery.widget.ron
```

## Animations

Parts of a widget that blink, fade or move over a few seconds. You make them in the
designer's **Animations** section and play them by name.

**Unity:** an Animator on a Canvas · **Unreal:** UMG widget animations

```ron
animations: [
    (
        name: "RecBlink",
        length: 1.0,
        looping: true,
        autoplay: true,
        tracks: [(part: "RecDot", change: Blink(every: 1.0, shown: 0.6))],
    ),
],
```

### WidgetAnimation

| Field | Type | What it does |
|---|---|---|
| `name` | `String` | To play it by |
| `length` | `f32` | Seconds |
| `looping` | `bool` | Starts again at the end. Otherwise it stays as it ends until stopped |
| `autoplay` | `bool` | Plays as soon as the widget is shown |
| `tracks` | `Vec<Track>` | What it changes |

### Track

| Field | Type | What it does |
|---|---|---|
| `part` | `String` | The `name` of the elements it changes. Parts of a widget shown inside count too |
| `change` | `Change` | `Blink(every, shown)`: shown for the first `shown` part (0 to 1) of every `every` seconds, else gone. `Fade(from, to)`: opacity from one to the other, 1 solid and 0 gone. The part and everything inside it fade. `Move(from, to)`: shifted from where its panel put it, in design pixels, without moving anything else |
| `ease` | `Ease` | `Linear`, `In` (starts slowly), `Out` (ends slowly), `InOut` |

### WidgetPlayer

A component the engine puts on each `ShownWidget`, with its autoplay animations
already playing.

| Syntax | What it does |
|---|---|
| `player.play(name)` | Plays it from the start (`PlayAnimation`) |
| `player.stop(name)` | Stops it and puts its parts back as they were |
| `player.stop_all()` | Stops them all |
| `player.is_playing(name) -> bool` | Playing, or ended and holding its last moment |
| `player.time(name) -> Option<f32>` | Seconds into it |

**Example**
```rust
fn fade_out_the_menu(mut players: Query<&mut WidgetPlayer>, menu: Single<Entity, With<ShownWidget>>) {
    if let Ok(mut player) = players.get_mut(*menu) {
        player.play("FadeOut");
    }
}
```

## Over the player's view

Widgets drawn flat over the whole picture while playing: a camcorder's REC and
clock, a health bar. Choose them in **World Settings** (select nothing in the
Outliner) under **Screen widgets**: **Add a widget...** adds one, the cross takes it
off. The last in the list is in front. They show once you press Play and go when
you stop. Changing the list while playing shows the change at once, and saving a
widget in the designer shows its new version within a second.

They're drawn on the screen at its own size, over the game's picture, grown or
shrunk from `design_height` to fit the screen's height, so they keep their share
of the screen at any resolution (like Unreal's DPI scaling, by the screen's
height). They stay sharp at a low render scale (`settings.set_render_scale`, the
project's default in `project.ron`): only the 3D picture's pixels get big, as
Unreal draws UMG at the window's resolution whatever `r.ScreenPercentage` is. A
game that wants chunky widget pixels uses a pixel font and whole design pixels. Its animations that play at once play there.
The mouse can't press their buttons yet, as it's held by the player's look.

In the level file they're the environment's `screen_widgets`, paths in `assets/`:

```ron
environment: (
    // ...
    screen_widgets: ["widgets/camcorder.widget.ron"],
),
```

Each one shown is an entity with `ShownWidget`, `WidgetFile` and `ScreenWidget(n)`,
its place in the list.

### Shown from game code

A class can show one itself with [`ctx.widgets().show`](ActorContext.md#widgetsshow),
which gives a handle, change its text with `ctx.widgets().set_part_text(handle, "Clock", text)`,
and take it away with `ctx.widgets().hide(handle)`; in [C++](Cpp.md) `widgets.show`,
`widgets.set_part_text` and `widgets.hide`. These
are drawn in front of World Settings' widgets, and go when you stop. The handle is
an entity with `CodeWidget` (its file and order) and, once text is set,
`WidgetTexts` (part name and text), which are put back each time it's built again.

The Apartment's classes no longer do: its `Camcorder` makes its writing from code
([`widgets.create_on_screen`](ActorContext.md#widgetscreate_on_screen), the REC dot
with `play_blink`) and runs its clock with `widgets.set_text`.

**Unity:** a Screen Space - Overlay canvas · **Unreal:** a widget added to the
viewport (`AddToViewport`)

## Placed in the level

A **Panel**: a flat panel in the world that shows widgets: a sign, a notice, a
screen, a keypad. **Add > Things > Panel**, or drag a widget file from the Content
Browser into the level, then set it up under **Details > Panel**. Game code fills it
with [`widgets.create_on_panel`](ActorContext.md#widgetscreate_on_panel), or it shows
a widget file. The file shows in the editor without pressing Play, and saving it in
the designer shows the new version within a second.

| Setting | Level file | What it does |
|---|---|---|
| Widget | `path` | The widget file in `assets/`, if it shows one |
| Size | `size` | Metres across and high. It stands on the object's origin, facing forward (+Z) |
| Sharpness | `lines` | Pixels from top to bottom (240). Across follows from the size |
| Glows | `glow` | Full colour in the dark, like a screen. Off: lit by the room, like paper |

```ron
kind: Panel((path: "widgets/notice.widget.ron", size: (0.45, 0.6), lines: 240, glow: false)),
```

Older level files call it `Widget((...))`; they still load. A file's
`design_height` decides how big its text is on the panel: with `lines: 240` and
`design_height: 240`, 13 px text is 13 of the panel's 240 pixels (widgets made from
code are always in the panel's own pixels). Parts the widget leaves clear are
see-through.

### Pressing its buttons

The engine has no key of its own for this: game code aims a pointer at panels and
presses it ([`widgets.aim_pointer`, `press_pointer`, `release_pointer`](ActorContext.md#widgetsaim_pointer),
Unreal's Widget Interaction Component). The Apartment's `Hands` class aims it where
the player looks, as far as they reach (2.5 m), and **E** presses it: the controls
light up under the middle of the view, and E presses them like the mouse button.
Something solid in front of a panel hides it; the wall it hangs on doesn't. A hidden
panel (Hidden in Game, or anything it's on hidden) isn't aimed at, as Unreal's hidden
widget components get no hits.

What its controls do goes to the class on the same object (**Details > Actor
class**), in Rust or C++, as `on_event(name, from)`, with `from` the object itself:

| Control | `name` |
|---|---|
| Button clicked | `"Clicked <name>"`, e.g. `"Clicked Key1"` |
| Check box ticked / unticked | `"Checked <name>"` / `"Unchecked <name>"` |
| Slider moved, text typed | `"Changed <name>"` |
| Text box sent with Enter | `"Sent <name>"` |

The value itself (how far the slider is, the text) comes with the widget functions
for game code.

**Example** (Rust)
```rust
fn on_event(&mut self, ctx: &mut ActorContext, name: &str, _from: Entity) {
    if name == "Clicked Key1" {
        ctx.sound().play(&self.beep);
    }
}
```

Widgets made from code call the function given to
[`widgets.on_clicked`](ActorContext.md#widgetson_clicked) instead.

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

**Unity:** a World Space canvas · **Unreal:** an actor with a Widget Component in
World space, pressed with a Widget Interaction Component

## Over a security camera's picture

A Security Camera placed in the level can have a widget drawn over its picture,
so it shows on every TV tuned to that camera: a label, a warning, a frame. Game code
makes one with [`widgets.create_on_camera`](ActorContext.md#widgetscreate_on_camera);
a widget file is chosen under **Details > Camera > Widget**. It's drawn in the editor too, without
pressing Play, and when you save the widget in the designer the TV shows the new
version within a second. Its animations that play at once play there.

A camera's picture is small (144 lines at the normal sharpness), so a widget made
for it is best given a smaller `design_height` (200 or so) to keep its text readable.

In the level file it's the camera's `widget`, a path in `assets/`:

```ron
kind: Camera((fov: 70.0, width: 192, widget: Some("widgets/cctv.widget.ron"))),
```

**Unity:** a Screen Space - Camera canvas on a camera that renders to a texture ·
**Unreal:** a widget drawn into a scene capture's render target

## ShownWidget

**Syntax**
```rust
commands.spawn(ShownWidget { widget, camera });
```
Draws `widget` over `camera`'s picture. The camera can be the player's view or a
security camera. Despawn the entity to take the widget away. If you change
`widget`, it is built again. Each element becomes a UI node with a
`WidgetPart { name, path }`. Widgets shown inside it are read through the
`WidgetLibrary`. A changed file shows the next time the widget is built.

**Example**
```rust
let widget = Widget::load(&asset_root().join("widgets/camcorder.widget.ron"))?;
commands.spawn(ShownWidget { widget, camera });
```

## WidgetEvent

What a control did. It's a Bevy event: read it with `EventReader<WidgetEvent>`.

| Field | Type | What it is |
|---|---|---|
| `widget` | `Entity` | The entity with the `ShownWidget` |
| `part` | `String` | The control's `name` |
| `says` | `WidgetSays` | What happened (below) |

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
  picture, where the crosshair is.
- **In the editor**, controls answer the mouse in the viewport only while playing.
- Only the left button is used. The wheel scrolls the scroll box under the mouse.
- `WidgetPointer` is the resource that holds all this: the camera, the position in
  the picture's pixels, and the button and wheel this frame. A tool can set it itself.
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
  text the keys before the game's input. The engine's own F (flashlight), Esc
  (frees the mouse) and the editor's Esc (stops Play) do this. C++ classes don't
  need it: their `input` is already guarded.
