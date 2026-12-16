# Sound

Goal: sound as complete as in Unreal for a horror game, set up in the editor from
files in `assets/Sounds`, with code for what the editor can't do. How to use it:
[CODING.md, Sound](../CODING.md#sound).

Rule: **no sound is named in Rust code.** Sounds are chosen in the editor: on a
placed sound, on a floor, or in a field of a class.

| Unreal | Here |
|---|---|
| Sound Wave | a file in `assets/Sounds` (.wav, .ogg, .mp3, .flac) |
| Ambient Sound | a placed **Sound** |
| Sound Attenuation | shape, falloff, curve, through walls |
| Sound Cue with Random node | choosing a folder |
| Sound Class / Mix | the game's sound groups (Project Settings > Sound) and Tools > Sound Volumes |
| Occlusion | through walls |
| Physical Material footsteps | Footsteps on an object |
| Audio Volume (reverb) | step 3 |
| Sound Cue graph, MetaSound | step 7, if it turns out to be needed |

## 1. Foundation
- [x] Import wav, ogg, mp3, flac; listen in the Content Browser
- [x] Placed sounds: loop, fade, volume, pitch, random variation, random pauses
- [x] Attenuation: sphere or box, falloff, three curves, left and right
- [x] Walls and closed doors make it quieter and duller
- [x] Folders as random sounds that never repeat twice in a row
- [x] Groups with their own volume
- [x] The groups are the game's, in Project Settings > Sound (editor item 10)
- [ ] From game code: a group's volume while playing (a players' options
      menu's sliders), in Rust and C++ together (Unreal
      `SetSoundMixClassOverride`); not part of roadmap item 23, which only
      brought existing functions to C++
- [x] From code: `play_sound`, `play_sound_with`, `start_sound`, `stop_sound`
- [x] Events `play` and `stop`, so an EventZone can start a sound
- [x] Door: open, close and locked sounds
- [x] Footsteps by floor, for the player and monsters

## 2. More that makes sound
- [ ] Landing, jumping, and crouching quietly (with crouch)
- [ ] Physics props: hit sounds by how hard, scraping
- [ ] Flashlight click, tape and other pick-ups: chosen in the game's classes (rule 13)
- [ ] Surface presets: one asset with footsteps, hits and scrapes per material
- [ ] Sound on any object without placing a second one
- [ ] Sound of a video on its TV

## 3. Rooms
- [x] Reverb zones: a box with presets (bathroom, hall, cellar), blended at the edges
- [x] Ambience zones: wind and rain change when you go inside
- [ ] Sound comes through the open door, not straight through the wall
- [ ] Quieter behind you, and duller far away

## 4. Music and tension
- [ ] Music that crossfades, with layers for calm, tense and chase
- [ ] Stingers: a hit for a scare, with everything else going quiet for a moment
- [ ] Long files play from disk instead of memory
- [ ] Heartbeat and breathing by stamina and fear

## 5. Gameplay
- [ ] Noise: `make_noise(at, range)` and footsteps, doors and hits making it; a
      class gets `on_noise(at, loudness)`. Game: the monster that listens (rule 13)
- [ ] Phone, radio and tape player: a "small speaker" filter
- [ ] Voice lines with subtitles

## 6. Editor
- [x] Waveform and length in the Content Browser
- [x] Drag a sound into the viewport
- [ ] Attenuation presets shared by many sounds
- [ ] See while playing which sounds are heard, and why not
- [ ] Sounds on the sequencer's timeline

## 7. Only if needed
- [ ] Sound graphs: combine, delay and switch sounds without code
- [ ] 3D for headphones (HRTF)
- [ ] Microphone input (*Relive the Fear*)
