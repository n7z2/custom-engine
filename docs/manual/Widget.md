# Widget

`Widget`, `Element`, `ElementKind`, `ShownWidget`, in `use ps2_engine::widget::*`

Your game's own interface, like a camcorder's REC and clock, a note, or a health bar.
It is made of building blocks and kept in a `.widget.ron` file in `assets/`.
Panels hold other elements and lay them out. The other elements show something.

**Unity:** a Canvas with UI elements, saved as a prefab · **Unreal:** a UMG Widget Blueprint

> Coming next (see [roadmap/UI.md](../roadmap/UI.md)): buttons, sliders and other
> elements you use; a designer in the editor; placing widgets in the level and on
> cameras; and `ctx.show_widget` for game code. Until then a widget is written by
> hand and shown from your own Bevy code with `ShownWidget`.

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

### TextLook

| Field | Type | What it does |
|---|---|---|
| `text` | `String` | What it says |
| `size` | `f32` | Letter height in design pixels. 16 by default |
| `colour` | colour | White by default |
| `font` | `String` | A `.ttf` or `.otf` file in `assets/`, such as a pixel font. Empty means the engine's own font |
| `outline` | `Option<colour>` | An edge one pixel wide around the letters: `Some((0.0, 0.0, 0.0, 1.0))` |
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

## ShownWidget

**Syntax**
```rust
commands.spawn(ShownWidget { widget, camera });
```
Draws `widget` over `camera`'s picture. The camera can be the player's view or a
security camera. Despawn the entity to take the widget away. If you change
`widget`, it is built again. Each element becomes a UI node with a `WidgetPart { name }`.

**Example**
```rust
let widget = Widget::load(&asset_root().join("widgets/camcorder.widget.ron"))?;
commands.spawn(ShownWidget { widget, camera });
```
