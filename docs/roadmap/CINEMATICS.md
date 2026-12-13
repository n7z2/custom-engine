# Cutscenes and story scenes

Goal: games told like *Indigo Prophecy*: movie-style cameras, split screen, acted
scenes, choices against the clock and action scenes played with buttons.

How the work is split, like in Unreal: **animation is made outside the engine**
(Blender, motion capture, Mixamo) and imported as glTF with its bones and shape
keys. **The engine arranges it**: which animation plays when, on whom, from which
camera, with which sound. Face and lip-sync animation itself is in
[ENEMIES.md](ENEMIES.md) step 1.

As rule 13 says, the engine gives the building blocks; split screen, dialogue,
quick time events and story choices are game code built from them.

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
## 3. Several views on screen (split screen is built from these)
- [ ] Any camera drawn into any rectangle of the screen, several at once, in an
      order, with a border; moved, resized, shown and hidden from game code and
      sequences (Unreal: viewport layouts, a scene capture shown in UMG; Unity:
      `Camera.rect`)
- [ ] Input still goes to the player whichever views are shown
- [ ] Example in the Apartment: a split-screen moment written in C++ from them
## 4. What dialogue is built from
- [ ] Voice lines played with timed subtitle text, from code and sequences
- [ ] Heads and eyes turned toward a point or actor, lip sync played with a voice
      line (with [ENEMIES.md](ENEMIES.md) step 1)
- [ ] Example in the Apartment: lines, choices with a timer and remembered answers
      written in game code from widgets, timers, data assets and saved values
## 5. What action scenes are built from
- [ ] Input read in time windows: press, hold, presses counted, stick directions and
      gestures (with input actions, [GAME_CODE.md](GAME_CODE.md) 4)
- [ ] Sequences that branch, jump to a point or another sequence from code, and
      wait for code
- [ ] Example in the Apartment: quick time events (prompts, mashing, failing back to
      a checkpoint) written in game code from them
## 6. What story is built from
- [ ] The player taking control of any character and giving it back (Unreal:
      `Possess` / `UnPossess`)
- [ ] Example in the Apartment: switching characters, meters such as sanity and
      scenes that branch on what you did, written in game code from saved values,
      events and sequences
