# Blender guide

Settings for making models in Blender that look and work right in this engine.
Kept up to date with the engine (rule 10 in [RULES.md](RULES.md)): when the engine
changes how it loads, lights, collides or animates models, this guide changes in the
same commit.

Lines marked **(engine)** are how the engine works now; the rest are recommendations
for the PS2 look.

## Scene setup
- **Units:** Metric, Unit Scale 1.0. 1 Blender unit = 1 metre in the engine.
  A door is about 2.0 m tall, a ceiling 2.4 to 2.7 m.
- **Up axis:** leave Blender's Z-up; the glTF exporter turns it into the engine's
  Y-up (+Y Up, on by default).
- **Apply transforms** before export (Ctrl+A → All Transforms), so scale is 1 and
  rotation is 0 in the engine.
- **Origin:** at the bottom centre for things that stand on the floor (furniture,
  props), so they sit on the floor when placed; at the hinge for doors.

## Export
- **Format:** glTF Binary (`.glb`) **(engine)**. It holds the textures inside. A
  `.gltf` also works, but its texture files must stay in the same folder.
- **Where:** in the game's `assets/` folder, e.g. `test_level/assets/Meshes/Kitchen/`.
  It then shows in the editor's Content Browser.
- **Include:** Selected objects or the whole scene; Mesh → UVs, Normals, Vertex
  Colors on; Apply Modifiers on.
- **One object or one room per file** is easiest to place and reuse.

## Shape and detail (PS2 look)
| What | Triangles |
|---|---|
| Small prop (cup, phone, book) | 50 to 500 |
| Furniture (chair, bed, fridge) | 300 to 2,000 |
| Character | 2,000 to 6,000 |
| Room shell (walls, floor, ceiling) | as low as possible, plus the cuts below |

- **Vertex lighting needs vertices (engine).** Placed lights are baked into the
  corners of the triangles, not into pixels. A wall that is one big quad gets
  one flat shade. Cut floors, walls and ceilings into roughly 0.5 m squares
  (Subdivide, or a loop cut every half metre) where you want light pools and
  soft shadows.
- **Shade Flat or Smooth** as wanted; Auto Smooth / sharp edges are exported as
  normals.
- **Close holes and avoid zero-thickness walls** the player can see from behind.

## Materials
The engine turns Blender's Principled BSDF into its PS2 material **(engine)**. It
keeps only:

| Blender | Engine |
|---|---|
| Base Color texture (Image Texture into Base Color) | the texture |
| Base Color colour (no texture) | the colour |
| Emission colour, not black | glows: drawn at that colour, not lit (neon, screens, lamp shades) |
| Alpha: Blend Mode / Alpha Clip | see-through or cut-out (leaves, fences, glass) |

- **Ignored for now:** normal maps, roughness, metallic, specular. They are thrown
  away, so don't spend time on them for the PS2 look. (Planned as an option, see
  [roadmap/RENDERING.md](roadmap/RENDERING.md).)
- **One material per surface type** (wood, wallpaper, tiles). Fewer is faster.
- **Tiling:** UVs can go past 0–1 to repeat a texture. The engine can also tile a
  texture per object in Details.

## Textures
- **Size:** 128 to 256 px for most things, 512 for close-up hero items (a note, a
  photo), 64 to 128 for background clutter. About 128 px per metre on walls.
- **Square, power of two** (64, 128, 256, 512): needed for mipmaps to look right.
- **PNG or JPG.**
- **Blocky up close (engine):** textures are shown with nearest filtering, so
  pixels show as squares. Paint with that in mind; smooth filtering is planned as
  an option.
- **Paint big, export small:** painting or baking at high resolution and scaling
  the result down usually looks better than painting small.
- **Bake detail into the colour texture:** dirt, edge wear and ambient occlusion
  belong in the Base Color, since the engine has no normal maps.

## Lighting
- **Don't export Blender lights or cameras.** Lights are placed in the editor and
  baked by the engine (rule 1).
- **Vertex colours** on static level meshes are overwritten by the baker **(engine)**.
  Don't rely on painted vertex colours there.

## Collision
- **Level meshes (engine):** collide using their own triangles. Keep hidden
  detail (cables, tiny knobs) in a separate object if it shouldn't trip the player.
- **Physics props (engine):** collide as a convex hull of each mesh part. A
  hollow thing (a box, a bin) needs several parts if things should fall inside it.
- Collision shape and physics are set per object in the editor's Details panel.

## Characters and animation
- **Rig:** an Armature. Mixamo models work **(engine)**: the script
  `tools/blender/mixamo_to_glb.py` merges a character FBX and any number of
  animation FBXs into one `.glb` with named clips (command in the README,
  "Mixamo").
- **In the editor:** right-click the `.glb` → **Place animated**. Its clips show
  in Details with **Play** and **Bake → Sequencer**.
- **Every animation (Action) in the file becomes a named clip** in the engine
  **(engine)**. Push each Action to an NLA track or use the exporter's
  "Animation → Actions" mode so all of them are exported. Name them plainly:
  `Idle`, `Walk`, `Run`.
- **Frame rate:** 30 fps is enough.
- **Face animation and lip sync:** make them as shape keys in Blender. Playing
  them is planned ([roadmap/ENEMIES.md](roadmap/ENEMIES.md) step 1).

## Checklist before export
1. Scale applied, origin in the right place, 1 unit = 1 m.
2. Walls and floors cut into about 0.5 m squares.
3. Textures 256 px or less (512 for hero items), power of two.
4. Only Base Color, Emission and Alpha used in materials.
5. No lights or cameras exported.
6. Saved as `.glb` in the game's `assets/` folder; credited in its `CREDITS.md`
   if not made by you (rule 7).
