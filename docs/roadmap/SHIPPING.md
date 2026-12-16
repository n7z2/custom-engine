# A finished game

Goal: the 10 minute game in [FEATURE_COMPLETE.md](../FEATURE_COMPLETE.md), on a
friend's computer.

Rule 13: the engine gives pause, level loading, saving values, settings storage and
the build; the menus, what is saved and when are written in the game.

## 1. Around the game
- [ ] Main menu, pause, quit
- [ ] Settings: volumes (the groups exist), mouse, resolution, brightness
- [ ] Loading screen, ending, credits (also from `assets/Sounds/CREDITS.md`)
## 2. Saving
- [ ] Checkpoints and save points
- [ ] What's saved: level, position, doors, inventory, flags
## 3. Handing it out
- [ ] One command makes a folder with the game and its assets, without the editor
- [ ] **Export > Export Game** (Unreal's Platforms > Package Project, rule 15's
      name) on the right of the editor's top bar, after Select (left out of
      roadmap item 21 part 3 until it exists); packaging settings (which levels,
      the start level) in Project Settings
- [ ] Only the assets the game's levels use go in, packed into a few files
- [ ] Name, icon, crash log
- [ ] Tested on a computer without Rust
