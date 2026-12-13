# Cutscenes and story scenes

Goal: games told like *Indigo Prophecy*: movie-style cameras, split screen, acted
scenes, choices against the clock and action scenes played with buttons.

How the work is split, like in Unreal: **animation is made outside the engine**
(Blender, motion capture, Mixamo) and imported as glTF with its bones and shape
keys. **The engine arranges it**: which animation plays when, on whom, from which
camera, with which sound. Face and lip-sync animation itself is in
[ENEMIES.md](ENEMIES.md) step 1.

## 1. Sequences (like Unreal's Sequencer)
- [x] Sequence assets: a timeline with tracks for objects and bones, saved as
      `.sequence.ron` (`anim/sequence.rs`); more kinds of tracks below
- [ ] Tracks: camera cuts, object moves, animations, sounds, subtitles, events
- [x] Sequence editor in the editor: scrub, play, keyframes ([EDITOR.md](EDITOR.md) 12)
- [ ] Sequencer as Unreal's: tracks added with **+ Track**, keys on a timeline you
      can drag, a curve editor, folders of tracks, a camera cut track
- [ ] Play from game code and events, skip, wait until done
- [ ] Animations blended in and out where a sequence starts and ends
## 2. Cinematic cameras
- [ ] Camera moves: rails, dolly, follow, look at, smooth blends between cameras
- [ ] Depth of field, letterbox bars (with [UI.md](UI.md) step 5)
- [ ] Gameplay cameras chosen per room or zone (with [CAMERAS.md](CAMERAS.md) step 4)
## 3. Split screen
- [ ] Two or more camera views at once in boxes, from sequences and game code
- [ ] Boxes slide in, resize and close; the player can still move in one of them
## 4. Dialogue
- [ ] Dialogue assets: lines, voice files, subtitles, who speaks
- [ ] Choices, with an optional timer; the answer remembered (with saving)
- [ ] Characters look at whoever speaks, play their lip sync
## 5. Action scenes (quick time events)
- [ ] Copy the prompts: buttons or stick directions shown on screen in time
- [ ] Mash a button, hold a button; how well you did changes the scene
- [ ] Gestures with the stick for actions (pull to open, push to shove)
- [ ] Failing branches to another sequence or back to a checkpoint
## 6. Story
- [ ] Several playable characters; switch between them per chapter or scene
- [ ] Meters such as mood or sanity that game code and events change
- [ ] Branches: what you did changes later scenes (with saving)
