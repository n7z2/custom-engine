# Object settings (Details)

Goal: click anything in the level and change everything about it without code, as in
Unreal's Details. Each setting also works on several objects at once, can be undone and
is saved with the level.

How it's built: `crates/editor/src/details.rs` edits a copy of the object's
`LevelObjectData`. A new setting is a field there, a widget in Details and a name in
`copy_changes_to`.

## 1. Physics
- [x] Simulate physics: falls and can be pushed while playing
- [x] Mass, gravity, friction, bounciness, drag; ready-made: wood, metal, rubber, ice…
- [x] Can't move or turn along chosen directions
- [x] A push at the start; hang still until touched
- [x] Sound when it hits something
- [ ] Choose where its centre of mass is
- [ ] Hinges, ropes and springs: swinging lamps, chains
- [ ] Breaks into pieces when hit hard enough
- [ ] Wind and push zones; water things float in

## 2. Collision
- [x] Solid or not
- [x] Invisible walls (Hidden in game)
- [ ] Simple shapes instead of the exact mesh: box, ball, capsule
- [ ] Who it stops: player, enemies, things, sight
- [ ] Show collision in the viewport

## 3. Material
- [x] Colour, see-through, texture, tiling, glow, moving textures
- [x] Drag a texture from the Content Browser onto an object
- [ ] One material for each part of a model
- [ ] Materials saved as files, used by many objects
- [ ] Animated textures (frames), reflections the PS2 way
- [ ] Cut-out edges for leaves and fences

## 4. Rendering
- [x] Static, blob shadow, hidden in game
- [ ] Only show within a distance; simpler model far away
- [ ] Two-sided
- [ ] Draw outlines or highlight when looked at

## 5. Shape
- [x] Change size, kind and steps of a shape after placing it
- [ ] Round edges, more or fewer sides
- [ ] Join and cut shapes

## 6. Behaviour without code
- [x] Actor class and its settings
- [ ] Several behaviours on one object
- [ ] Ready-made: spin, float up and down, move between points, open and close
- [ ] Can be picked up, inspected, thrown
- [ ] Tags, to find objects by and to choose what E does (the Details side of
      [GAME_CODE.md](GAME_CODE.md) 1)
- [ ] Attach to another object, or to a bone

## 7. The panel
- [x] Search, back to the default per setting
- [x] Several objects at once
- [ ] Copy and paste settings between objects
- [ ] Remember which sections are folded
- [ ] Favourite settings on top
