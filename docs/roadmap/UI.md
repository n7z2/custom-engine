# Widgets and screen effects

Goal: like Unreal's UMG. Any game builds its own interface (menus, a camcorder's
REC and clock, notes, health, subtitles) from engine building blocks, designed in
the editor and saved as assets, and controlled from game code. The engine has no
look of its own built in.

The first test: the VHS look moves out of the engine (`render/vhs.rs`) into the
test level, built only with what this plan adds.

Terms, as in Unreal:
- **Screen space**: drawn flat over the player's view (Unreal: added to the viewport,
  or a Widget Component in *Screen* space).
- **World space**: a flat panel in the level that you can walk around, such as a
  sign, a computer screen or a note on a wall (Unreal: Widget Component in *World*
  space).
- **On a camera**: drawn over a placed camera's picture, so it shows on the TVs
  that show that camera (Unreal: a widget drawn into a render target).

## 1. Building blocks
- [x] Panels that hold others: canvas (free placement with anchors), horizontal and
      vertical box, overlay (on top of each other), grid, scroll box
      (`UCanvasPanel`, `UHorizontalBox`, `UOverlay`…). *A scroll bar to drag is still
      to come; the wheel scrolls.*
- [x] Elements: text, image, border (a box with an edge, background and round
      corners), button, text box to type in, check box, slider, progress bar, spacer
- [x] Layout: anchors, alignment, padding, size to content or fill, min and max size
- [x] Looks: colours, pixel fonts from `assets/`, outline and shadow on text, the
      PS2 look (low resolution, no smoothing) by default
## 2. Widget assets and the designer
- [x] `.widget.ron` files in `assets/`, made of the building blocks, each with a name
      (Unreal: Widget Blueprint)
- [x] Widget designer in the editor: the widget on a canvas, a palette to drag
      elements from, a hierarchy, Details for the selected element, preview at the
      game's resolution. *Not yet: dragging elements around in the picture itself
      (they move by their offset in Details).*
- [x] Widgets inside widgets (a "Battery" widget used in a "Camcorder" widget)
- [x] Simple animations made in the designer: blink, fade, move, played from code
      (Unreal: widget animations)
## 3. Where widgets show
- [x] Screen space: over the player's view, chosen in World Settings (`screen_widgets`)
- [x] World space: a Widget object placed in the level, lit or glowing
- [x] World space: looking at a placed widget and pressing E clicks its buttons. The
      click reaches the class on the same object as `on_event("Clicked <part>", widget)`,
      which C++ classes already get, so it needs no new C++ function
- [x] On a camera: over a placed camera's picture
- [x] In the editor: placed and previewed without pressing Play
## 4. Game code
- [x] `ctx.show_widget(&self.widget, WidgetSpace::Screen)` gives a handle;
      `ctx.hide_widget(handle)` (`CreateWidget` + `AddToViewport`). *Only the
      player's view so far; `WidgetSpace::Camera` to come*
- [ ] Change parts by name: `ctx.set_text(handle, "Clock", "03:14:07")`, `set_image`,
      `set_visible`, `set_colour`, `play_widget_animation` (UMG bindings). *`set_text`
      done, in Rust and C++*
- [ ] Events back from widgets: a button sends an event to the actor that showed it
      (`OnClicked`)
- [ ] A widget field in a class, chosen in Details, so no path is written in code
- [ ] Manual pages for all of it (rule 8)
- [ ] Every one in C++ in the same commit (rule 11). They're made to cross: a shown
      widget is an entity (`u64`), parts are named by text, events arrive at
      `on_event`. So `Ps2Api` gets `show_widget(ctx, path, space) -> u64`,
      `hide_widget`, `set_widget_text(ctx, widget, part, text)`, `set_widget_visible`,
      `set_widget_colour` (four floats), `play_widget_animation(ctx, widget, name)`,
      and `ps2::Context` gets the same names as Rust. *`show_widget`, `hide_widget`
      and `set_widget_text` done (API version 2)* The Bevy-level `ShownWidget`,
      `WidgetPlayer` and `WidgetEvent` stay for Rust tools, not game code
## 5. Screen effects (post-process materials)
- [ ] A shader file in `assets/` (`.wgsl`) with named settings, run over a camera's
      picture (Unreal: post-process material)
- [ ] Put one on the player's view, on a placed camera, or on everything inside a box
      in the level (Unreal: Post Process Volume)
- [ ] Settings changed from Details and from code: `ctx.set_effect_value(...)`
- [ ] Hot reload: change the shader file, see it without restarting
## 6. The engine's own interface as assets
- [ ] The crosshair and "[E] Open" (`hud.rs`) become a default widget asset that a
      game can replace
- [ ] The VHS look rebuilt in `test_level/`: a post-process shader, a "Camcorder"
      widget and a class that runs the clock. `render/vhs.rs` and the `vhs` setting
      of cameras removed from the engine
