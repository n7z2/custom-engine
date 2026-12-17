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
- [x] Many copies of a model (grass, plants, trees scattered in Blender) drawn in
      batches; small ones hidden with distance
- [ ] Wind sway as a material option
- [ ] Cut-out leaves and grass sorted and lit right in both lighting methods
- [x] Big areas split into chunks in Blender so far parts can be skipped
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
- [x] Part 2, many copies of a mesh in a model, drawn together, hidden with
  distance (`copies.rs`; Properties > Copies of ..., saved in the object's `copies`).
  Decided:
  - Found by themselves: a mesh that's in a model's file 50 times or more
    (`LEAST_COPIES`), however Blender scattered it. Linked duplicates and particles
    export with the exporter's defaults. Geometry Nodes need Data > Scene Graph >
    Geometry Nodes Instances on: without it Blender leaves them out and the file
    doesn't say so, so it's in the tooltip of Properties > Model. GPU Instances
    works too (`models/listed_copies.rs`)
  - No drawing path of our own: Bevy draws what shares a mesh and a material with
    one draw. So copies keep theirs (no baked mesh each, one material for a `Look`)
  - Lit per vertex, each copy has one colour of light with a direction in its
    `MeshTag`, as moving objects have: no shader change and 4 bytes a copy. A light
    for each corner would need a mesh or a texture for each copy. Seen from above
    only, at five places in it, so it's as bright as the ground it stands on. A
    copy isn't in its own way
  - Copies of 1 m or more cast baked shadows, smaller ones none (the ground is lit
    every half metre or so); per pixel all do. Cast shadows turns it off
  - Chunks: ground is cut into objects in Blender, each left out by itself when out
    of view. Copies aren't grouped: Bevy leaves out each by itself, by view and by
    distance, which is finer
  - What they cost (dev build): for each 10,000 copies about 2.4 ms a frame lit per
    vertex and 5 ms per pixel, and 14 to 25 KB of memory each (two entities a copy).
    So keep to about 10,000 in a level lit per pixel and 20,000 per vertex, thinned
    out far away: a judgement from those costs, not a limit that was measured. Many
    more need grouping ("Later" below)
  - Hidden with distance: each copy goes at one of 16 distances between the two
    set, fading out by dither: all are whole up to the first, none are there from the
    second. Off unless set. Not in the flat views (Top, Front).
    Any object has Rendering > Hide beyond, which hides at once
  - Solid unless set (Solid), as every part of a model was before, except a mesh whose
    materials are all cut out or see-through in the file: grass, reeds, leaf litter.
    Not by size: a small step or tile would be fallen through. A tree with an opaque
    trunk is solid, leaves too. Read as the model is placed, from the file's own
    materials, so a Look or PS2 Materials changes nothing. Wire fences and glass
    panes, 50 or more of them, need Solid set; so do tiles whose image's alpha is
    linked in Blender though nothing in it is see-through. Small opaque things (pebbles) are
    solid: each 1,000 cost about 0.5 ms a frame while playing, as the physics looks at
    each, and unticking Solid saves it. A physics object has the shape of all its
    parts, whatever Solid says
  - Copies of an object that isn't Static are lit with it as it moves, in one colour
    for all of it, as its other parts are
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
  - Decided with the user: woods, seen from the living room window. A strip of wet
    grass, then dark trees with fog between them. Outside is only sky, clouds and rain
    now, so below the horizon the window shows a black plane
  - A gap in the trees where the moon shines in (its way comes from Night Sky, and
    moves with the time of day), so the shaft and the window's shadow on the floor
    stay. Per pixel, a few branches at the gap's edges may cast swaying shadows inside
  - To look at only for now: no way out, nothing to walk on. Walking in it is later,
    if the user asks

Later (left out of part 2):
- [ ] Game code: adding, removing and counting copies (Unreal's
      `UInstancedStaticMeshComponent::AddInstance`). Nothing needs it yet, and a copy
      added in play needs light of its own, lit per vertex. And Hide beyond from game
      code (Unreal's `SetCullDistance`): when one distance changes or goes, every mesh
      that has one is sent to the graphics card again, so a game changing them each
      frame beside a big scatter would pay for all of it each time
- [ ] Many more copies than 20,000: groups of them as one thing to leave out, to light
      and to bump into, with one list of places on the graphics card (Unreal's
      hierarchical instanced static mesh)
- [ ] Simpler meshes far away (Unreal's LODs), and Hide beyond fading out
- [ ] A mesh under 50 times in a file drawn together when asked for (Unreal's
      instanced static mesh takes any number)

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

Known (found in part 2, older):
- [ ] Lit per vertex, Wireframe and Lit Wireframe draw stray lines for everything
      that's baked (LayersTest shows it, also in the build before)
- [ ] Lit per pixel, a texture is now and then drawn (it seems) without its smaller copies for the
      whole run, if it loads in the frame its material is made (session 118's log,
      "Found, not fixed": what fixes it in `mipmap.rs`, and why it isn't): once in 7
      runs of one view, in the build before too. Makes picture comparisons stray
