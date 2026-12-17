# World building (the Add menu)

Goal: everything you need to put a level together, inside and outside, is under
**+ Add**, as in Unreal's Place Actors panel and Quick Add menu (rule 15). The list is
in `crates/editor/src/add.rs`. Models come finished from Blender; this plan is about
what's placed around them.

What there is: shapes to block out rooms, skies, volumetric clouds, rain, snow and
mist, particle emitters, sound zones, lights, cameras, TVs, players and stand-ins,
helpers (invisible wall, empty), and the game's own classes under Custom Scripts.

## 1. Shapes
- [x] Cube, plane, sphere, cylinder, capsule, cone, ring, pipe, ramp, stairs
- [x] Wall with a door or window opening
- [ ] Spiral stairs, arch, curved wall, fence, railing
- [ ] Pipes and cables along a line you draw (Unreal's splines)
- [ ] Text in the world: signs, writing on a wall
- [ ] Decals: blood, dirt, posters on any surface

## 2. Sky and light for the whole level
Unreal 5 lights a level with placed actors, not World Settings; we move to the same
([EDITOR.md](EDITOR.md) 5).
- [x] Night, dusk, day and storm, all adjustable; stars, moon or sun, lightning
- [x] A panorama picture as the sky
- [ ] Directional Light: the sun or moon as an object you turn with the gizmo
- [ ] Sky Light: the light from the sky, also baked
- [ ] Height fog as an object: thicker lower down, its colour from the sky
- [ ] Skyboxes of six pictures
- [x] Time of day: sky and light change together, set on the Sky or from game code (roadmap item 28 part 3b, [Rendering](RENDERING.md) 7)

## 3. Clouds
- [x] Volumetric: height, thickness, cover, density, wind, colours
- [ ] Shadows of clouds on the ground
- [ ] Flying through them

## 4. Weather
- [x] Rain, snow, mist
- [ ] Rain stops at roofs and follows the player
- [ ] Wet ground, drops on the camera
- [ ] Thunder after lightning; weather that changes while playing

## 5. Particles
Kept simple on purpose: no Niagara-style graph (see [EDITOR.md](EDITOR.md), "Left to
Blender"). Effects can be pictures in frames or animated meshes made in Blender,
played by an emitter.
- [x] Emitter with smoke, dust, fire, sparks; everything adjustable
- [ ] Flipbook pictures (frames in one texture) and meshes from Blender as particles
- [ ] Bursts, switched on and off by events and code
- [ ] Bounce off the floor, trails
- [ ] Attach to a moving object (with `attach`)

## 6. Outside
- [ ] Landscape mode: terrain raised, lowered, smoothed and painted with layers
- [ ] Foliage mode: grass, bushes and trees (models from Blender) painted on
- [ ] Water with waves
- [ ] Roads along a line

## 7. Volumes
Boxes that block nothing and change something inside them, as Unreal's volumes.
They are made from the collision volumes of [GAME_CODE.md](GAME_CODE.md) 3.
- [x] Sound zones: echo, and outside sounds muffled inside
- [ ] Trigger volume: tells game code who enters and leaves
- [ ] Post-process volume: the look inside it (fog, colour, screen effects)
- [ ] Blocking volume (exists as Invisible Wall), Kill Z volume, pain volume
- [ ] Music and ambience volumes; camera volumes (fixed cameras, [CAMERAS.md](CAMERAS.md) 4)
- [ ] Ladders, climbing, water
- [ ] Navigation bounds and areas where enemies can't go ([ENEMIES.md](ENEMIES.md) 2)
- [ ] Every volume drawn and resized by dragging its faces in the viewport

## 8. The menu
- [x] Sorted with icons, in the menu bar and the toolbar
- [x] Helpers (engine) and Custom Scripts (the game's classes) apart
- [ ] Place Actors panel as Unreal's: a dockable tab with categories down the side
      (Recently Placed, Basic, Lights, Shapes, Visual Effects, Volumes, All Classes),
      search, drag into the level
- [ ] Quick Add (+) in the main toolbar with the same lists
- [ ] Right-click in the viewport to add there

## Outdoors from Blender (roadmap item 30)
Terrain and plants are made in Blender, not with in-editor sculpting and foliage
tools (decided 2026-12-16; modelling stays in Blender, EDITOR.md "Left to
Blender"). The engine shows them well:
- [x] Ground textures blended by vertex colours or a mask painted in Blender
- [ ] Many copies of a model (grass, plants, trees scattered in Blender) drawn in
      batches; small ones hidden with distance
- [ ] Wind sway as a material option
- [ ] Cut-out leaves and grass sorted and lit right in both lighting methods
- [ ] Big areas split into chunks in Blender so far parts can be skipped
- [ ] The Apartment: a small yard or patch of woods outside, from Blender

### Roadmap item 30 in parts (planned 2026-12-17)
Each part builds, passes the tests, and leaves what's there as it was in both
lighting methods.
- [x] Part 1, ground textures blended where they're painted in Blender: up to three
  over a surface's own (Properties > Texture Layers; saved in the object's `Look`).
  Decided:
  - Painted red, green and blue are the layers, black the surface's own texture.
    Read from the mesh's Color Attribute, or from a Mask image if one's chosen. All
    of Blender's exporter settings stay at their defaults: no custom properties or
    special names to remember
  - Blender 5.0 writes a fake all-white `COLOR_0` and the painted one as `COLOR_1`
    when the material's nodes don't use it, which Bevy's loader leaves out: our
    `ModelLoader` (`models.rs`) wraps Bevy's and reads both. A white `COLOR_0`
    counts as not painted
  - The weights have a place of their own on the mesh (`PAINTED_WEIGHTS`, shader
    location 8), as vertex colours are where light is baked. Models with painted
    colours and no layers chosen look as before
  - Plain blending by weight. Layers have colour only: where one's painted, the
    surface's own normal, roughness and metal maps fade out
  - Textures in the per-pixel surface shader: at most **15 of the 16** every
    graphics card allows (Bevy's view 10, or 11 on cards that allow more; the
    surface's own 3; the layers 1, an array; the mask 1; was 13). Every surface
    is given them, but the shader of one without layers doesn't read the last two.
    One is left for parts 2 and 3
  - A model exported again while the editor runs is built anew and its light baked
    again; Bevy alone left baked copies as they were
- [ ] Part 2, many copies of a model in batches, hidden with distance; big areas in
  chunks. To know:
  - Baking gives every Static object a mesh of its own (its light is in its vertex
    colours), and a `Look` gives each part a material of its own: neither can be
    drawn in one batch with its neighbours. Copies need light per copy (one colour
    each, say) and one shared material
  - `build_changed_models` builds a changed model anew: copies must come along
- [ ] Part 3, wind sway; cut-out leaves and grass sorted and lit right in both
  lighting methods. To know:
  - Shadow and depth passes have shaders of their own (`nos_cutout_shadow.wgsl`):
    sway must be the same there. Its material struct must match the surface shader's
  - Backs of faces aren't drawn, and cut-out is below half alpha
  - The painted colours' alpha is kept in `PAINTED_WEIGHTS` and not used: it could
    say how much a leaf sways
- [ ] Part 4, the Apartment's yard or woods. To know: ground cut into squares of about
  half a metre takes baked light and painted edges well;
  `test_level/tools/make_layers_test.py` is an example of such ground

Later (left out of part 1):
- [ ] Normal, roughness and metal maps for each layer (Unreal's landscape layers
      have them): one array of packed maps fits in the last texture left
- [ ] Sharper edges between layers by height (Unreal's LB Height Blend)
- [ ] More than three layers

Known (found in review of part 1, not fixed yet):
- [ ] An animated model exported again while the editor runs keeps its old list of
      clips until the level is opened again, and goes back to its autoplay clip
- [ ] While playing in the editor, a model file loaded both animated and not is read
      twice, and its placed copies are built anew in the middle of play (not in a game)
- [ ] A layer whose file was missing stays off when the file appears, until the object
      is edited or the level opened again
- [ ] When another texture is chosen for a layer, the ground shows without its layers
      until that file has loaded (read in the code, not seen): keep the old ones until
      then
