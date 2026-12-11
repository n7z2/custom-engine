# Roadmap

## Next up

The goal is in [`FEATURE_COMPLETE.md`](FEATURE_COMPLETE.md). This is the order;
each is one or two sessions, and each gets a place in the Apartment level.

- [x] Actor classes in code, events, timers, Details class picker
- [x] Test apartment with real Blender models
1. [x] **Flashlight**: spot light, plus baked light on moving objects
2. [ ] **Sound**: 3D sounds, ambience, sounds on events, footsteps
3. [ ] **Camera monitors and VHS/CCTV overlay**
4. [ ] **Use prompt, text on screen, notes**
5. [ ] **Pick up, inspect, inventory, keys**
6. [ ] **More event types and conditions**
7. [ ] **Animated characters** (Mixamo, idle/walk/run)
8. [ ] **Enemy AI**: navigation, hearing, chase, getting caught
9. [ ] **Menus, saving, switching levels**
10. [ ] **Standalone build**

The phases below hold the details and everything beyond that.

## Phase 0: make it build and feel right
- [x] First `cargo build`: fix any Bevy 0.16 API drift (see README).
- [x] Viewport picking: click to select (Bevy `MeshPickingPlugin` on the
      viewport image, or ray-cast from the egui click position through the
      game camera).
- [x] Move/rotate/scale gizmo (`transform-gizmo-bevy`).
- [x] Save / load levels: Bevy `DynamicScene` (`.scn.ron`) of everything
      with `Name` + `Reflect` components. Add `#[reflect(Component)]` to the
      engine components.
- [x] Undo/redo: snapshot diffs of level objects (`editor/src/history.rs`), so
      tools need no undo code of their own.
- [ ] Dockable panels with `egui_dock` (tabs like UE: Outliner | Layers, etc.).

## Phase 1: rendering
- [ ] **Per-object light selection**: choose the N nearest dynamic lights per
      mesh instead of 8 global ones (needs a per-instance uniform/storage
      buffer, or Bevy's clustered lights read in the vertex shader).
- [ ] **Better dynamic shadows**:
      - projected texture shadows: render the character's silhouette from the
        sun into a small texture and project it onto the ground (MGS2 / SH2);
      - optional stencil shadow volumes for hero characters.
- [ ] Bake improvements: bounce light (1 bounce from vertex colours), area
      lights, sky occlusion, multithreaded baking,
      bake per level and save colours alongside the level.
- [ ] Lightmap UV2 option for big flat surfaces where vertex lighting is too
      coarse (some PS2 games mixed both).
- [ ] PS2-specific look switches (per material or global):
      - **Affine texture mapping** (PS1-style wobble). The PS2 was
        perspective-correct, but it's a fun toggle.
      - **Vertex snapping / jitter** to a low-precision grid.
      - **Texture palettes**: 4/8-bit indexed textures, palette swapping.
      - Interlace / field flicker filter, NTSC composite blur, 480i scanlines.
      - "Bloom" PS2 style: framebuffer feedback blending (half-res copy, offset, add).
      - Depth-based "fog of DOF" (blend a blurred copy by depth, like SH2/ICO).
- [ ] Environment maps via sphere-map reflection (the PS2 chrome look).
- [ ] Skybox / sky dome with vertex-coloured gradients.
- [ ] LOD groups and distance culling.
- [ ] Texture streaming: load mips and textures per area, evicting the
      far ones (great for big levels).

## Phase 2: animation (the UE-style sequencer)
- [x] Data model: object + bone transform tracks, linear/step keys, RON.
- [x] Bake clip → per-bone keys (`SkeletonBakeJob`).
- [ ] Bone selection in the viewport (draw the skeleton with gizmos, click joints).
- [ ] **Control rig**: IK controls (two-bone IK for arms/legs, look-at for
      head), FK/IK switching, controls keyed instead of raw bones, bake
      control rig → bones on export. Bevy 0.16 has no IK solver built in;
      write a two-bone analytic solver (~100 lines) and a CCD/FABRIK for chains.
- [ ] Curve editor: Bezier tangents per key, auto/flat/linear tangent modes.
- [ ] Additive layers: play a Mixamo clip and add hand-keyed tweaks on top.
- [ ] Export: `Sequence::to_animation_clip()` → save into the model's
      library (and optionally write `.glb` back for Blender round trips).
- [ ] Event tracks (footstep sounds, VFX, gameplay events) and camera tracks
      for cutscenes (camera cuts, FOV).
- [ ] Retargeting between rigs (Mixamo → custom skeleton) via a bone-name map.
- [ ] Root motion extraction for non in-place Mixamo clips.
- [ ] Animation state machine / blend spaces (idle/walk/run by speed) using
      Bevy `AnimationGraph` blend nodes, edited as a graph in the editor.

## Phase 3: gameplay framework (PS2 genre staples)
- [x] Level collision + character controller (`avian3d`): walls, slopes, steps, jumping.
- [x] Physics props: dynamic objects (crates, barrels) the player can push, with
      a "Physics" setting in Details that is saved with the level.
- [ ] Ledge grab.
- [ ] Lock-on targeting and fixed / rail cameras (Silent Hill, RE, God of War),
      with camera volumes placed in the editor.
- [x] Trigger volumes and events (`EventZone`), doors.
- [ ] Lua (`mlua`) scripting.
- [ ] Pickups, levers, inventory.
- [ ] Save points / memory-card style save UI.
- [ ] Dialogue boxes, subtitles, FMV cutscenes (reuse `video.rs` full screen).
- [ ] Audio: positional SFX, reverb zones, music crossfade (`bevy_kira_audio`).
- [ ] Particles: billboard sprite particles with additive blending (`bevy_hanabi`
      or a small CPU emitter, which fits the look).
- [ ] Decals (blood, bullet holes, posters) projected onto level geometry.
- [ ] Water: scrolling vertex-coloured planes with vertex wave displacement.

## Phase 4: video / streaming
- [x] Video textures (test pattern + FFmpeg).
- [ ] Audio track from video files.
- [ ] Upload frames with `RenderQueue::write_texture` instead of replacing the
      `Image` each frame (saves allocations), and YUV→RGB in a shader.
- [ ] Render-to-texture screens: security cameras / mirrors (another camera
      rendering to a low-res image used by a `Ps2Material`).
- [ ] Level streaming: split levels into cells, load/unload by player position.

## Phase 5: tooling and shipping
- [ ] Asset pipeline: `.meta` import settings per file (scale, static/animated,
      nearest/linear, generate collision).
- [ ] Hot reload of shaders (Bevy does this with `file_watcher`) and assets.
- [ ] Build/package command: copy `assets/`, set `BEVY_ASSET_ROOT`, strip editor.
- [ ] Performance overlay (draw calls, verts, the "PS2 budget": aim for
      ~10–20k tris on screen for authenticity).
