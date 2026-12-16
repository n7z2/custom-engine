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
- [ ] Ground textures blended by vertex colours or a mask painted in Blender
- [ ] Many copies of a model (grass, plants, trees scattered in Blender) drawn in
      batches; small ones hidden with distance
- [ ] Wind sway as a material option
- [ ] Cut-out leaves and grass sorted and lit right in both lighting methods
- [ ] Big areas split into chunks in Blender so far parts can be skipped
