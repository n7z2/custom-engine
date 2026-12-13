# Characters and enemies

Goal: something that hunts you believably.

## 1. Animated characters
- [x] Mixamo models play their clips
- [ ] Idle, walk, run blended by speed
- [ ] Animation states, like Unreal's Animation Blueprint state machine but set up as
      data and driven from game code: which clip plays in which state, blend times.
      The clips themselves are made in Blender
- [ ] One-off animations from code and events: attack, open door
- [ ] Footsteps at the moment the foot lands
- [ ] Face animation: shape keys made in Blender (blinks, expressions) imported and played
- [ ] Lip sync: mouth shapes keyed in Blender, or made from a voice line's sound
- [ ] Eyes and head that look at things
## 2. Finding the way
- [ ] Navigation mesh made from the level, shown in the editor
- [ ] Walk around obstacles, open doors
Rule 13: the engine gives characters ways to move, see and hear; how a monster
behaves is the game's own class (the Apartment's `Stalker`).

## 3. Senses (engine)
- [x] Line of sight, being looked at
- [ ] View cone, light and crouching make a difference
- [ ] Hearing (with [SOUND.md](SOUND.md) step 5)
## 4. Behaviour (game code, in the Apartment)
- [ ] Patrol between points placed in the editor
- [ ] Suspicious, search, chase, lose you
- [ ] Getting caught: death scene, back to checkpoint
## 5. Beyond
- [ ] Retargeting between skeletons, root motion
- [ ] Control rig: IK for hands, feet and looking at you
