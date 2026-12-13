# Widgets and screen effects

Goal: any game builds its own interface (menus, a camcorder's REC and clock, notes,
health, subtitles, a keypad's display) **from game code**, out of engine building
blocks, like building UMG or Slate widgets in Unreal C++, or Unity's UI Toolkit from
script. The engine has no look of its own built in.

**Changed (2026-12-12):** the first version was designed in an editor (the Widget
Designer) and saved as `.widget.ron` files. It was hard to use (a text set to the
centre stayed at the top left) and kept the interface away from the code that runs
it. It is replaced: widgets are made and changed from code only, and the designer,
widget files and their loading are removed. What was learnt stays: anchors,
alignment, padding, pixel fonts, the PS2 look, and the three places a widget shows.

Terms, as in Unreal:
- **Screen space**: drawn flat over the player's view (added to the viewport).
- **World space**: a flat panel in the level that you can walk around, such as a
  sign, a computer screen or a keypad on a wall (a Widget Component in *World*
  space).
- **On a camera**: drawn over a placed camera's picture, so it shows on the TVs
  that show that camera (a widget drawn into a render target).

## 1. Building blocks, made from code
- [ ] Elements: text, image, box (background, edge, round corners), button, progress
      bar, spacer; panels that hold others: canvas (anchors), horizontal and vertical
      box, overlay, grid (`UTextBlock`, `UImage`, `UBorder`, `UButton`, `UCanvasPanel`…)
- [ ] Layout: anchors (centre really centres), alignment, offset, padding, size to
      content, fill, fixed size, in pixels of a 480-line picture
- [ ] Looks: colours, pixel fonts from `assets/`, outline and shadow on text, no
      smoothing
- [ ] Each element has a handle (an entity, `u64` in C++); children are added to a
      parent: `ctx.add_text(parent, "Prompt", style)`, `ctx.add_box(parent, …)`,
      `ctx.remove_widget(handle)` (`CreateWidget`, `AddChild`, `RemoveFromParent`)
## 2. Where widgets show
- [ ] Screen space: a root over the player's view (`ctx.screen_widget()`)
- [ ] World space: a root on a panel in the level, lit or glowing; a level object
      "Panel" (size, lines, glow) that game code fills
- [ ] On a camera: a root over a placed camera's picture
- [ ] Looking at a world-space button and pressing the game's use key clicks it; the
      click reaches the class as `on_event("Clicked <name>", widget)`
## 3. Changing them while playing
- [ ] `set_text`, `set_colour`, `set_visible`, `set_image`, `set_layout` by handle,
      or by name under a root (UMG bindings)
- [ ] Simple animations from code: blink, fade, move over time
- [ ] Events back: a button sends an event to the actor that made it (`OnClicked`)
## 4. Removing the old designer, every function in C++
- [ ] The Widget Designer, `.widget.ron` files, `WidgetLibrary` and the editor's
      widget screens removed; World Settings' screen widgets and the cameras' widget
      setting go too (game code shows them)
- [ ] The Apartment rebuilt in C++: crosshair and prompt (Hands), keypad (Keypad),
      camcorder and battery (Camcorder), CCTV overlay, the storage notice, the
      options menu
- [ ] Manual page "Widgets" rewritten for code (rule 8); every function in C++ in the
      same commit (rule 11)
## 5. Screen effects (post-process materials)
- [ ] A shader file in `assets/` (`.wgsl`) with named settings, run over a camera's
      picture (Unreal: post-process material)
- [ ] Put one on the player's view, on a placed camera, or on everything inside a box
      in the level (Unreal: Post Process Volume)
- [ ] Settings changed from Details and from code: `ctx.set_effect_value(...)`
- [ ] Hot reload: change the shader file, see it without restarting
## 6. The VHS look out of the engine
- [x] The crosshair and "[E] Open" are the Apartment's own (its `Hands` class)
- [ ] The VHS look rebuilt in `test_level/`: a post-process shader, a "Camcorder"
      widget made from code and a class that runs the clock. `render/vhs.rs` and the `vhs` setting
      of cameras removed from the engine
