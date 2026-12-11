# World building (the Add menu)

Goal: everything you need to block out a level, inside and outside, is under **+ Add**,
as in Unreal's Place Actors or Unity's GameObject menu. The list is in
`crates/editor/src/add.rs`.

## 1. Shapes
- [x] Cube, plane, sphere, cylinder, capsule, cone, ring, pipe, ramp, stairs
- [x] Wall with a door or window opening
- [ ] Spiral stairs, arch, curved wall, fence, railing
- [ ] Pipes and cables along a line you draw
- [ ] Text in the world: signs, writing on a wall
- [ ] Decals: blood, dirt, posters on any surface

## 2. Sky
- [x] Night, dusk, day and storm, all adjustable; stars, moon or sun, lightning
- [x] A panorama picture as the sky
- [ ] Skyboxes of six pictures
- [ ] Time of day: sky and light change together
- [ ] The sun or moon as a light you turn with the gizmo

## 3. Clouds
- [x] Volumetric: height, thickness, cover, density, wind, colours
- [ ] Shadows of clouds on the ground
- [ ] Flying through them

## 4. Weather
- [x] Rain, snow, mist
- [ ] Rain stops at roofs and follows the player
- [ ] Wet ground, drops on the camera
- [ ] Thunder after lightning; weather that changes while playing
- [ ] Fog zones: thicker in the cellar

## 5. Particles
- [x] Emitter with smoke, dust, fire, sparks; everything adjustable
- [ ] Bursts, switched on and off by events
- [ ] Bounce off the floor, animated pictures, trails
- [ ] Attach to a moving object

## 6. Outside
- [ ] Terrain: raise, lower, paint
- [ ] Grass and trees painted on
- [ ] Water with waves
- [ ] Roads along a line

## 7. Volumes
- [x] Sound zones: echo, and outside sounds muffled inside
- [ ] Box zones drawn in the viewport: trigger, hurt, fog, music, camera
- [ ] Ladders, climbing, water
- [ ] Where enemies can and can't go

## 8. The menu
- [x] Sorted with icons, in the menu bar and the toolbar; game classes under Gameplay
- [ ] Search, recently used, right-click in the viewport to add there
- [ ] Drag out of the menu into the level
