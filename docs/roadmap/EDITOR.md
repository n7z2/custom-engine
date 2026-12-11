# Editor

Goal: building a level is as quick as in Unreal, and pleasant for hours. How to use
it: [README, Editor](../../README.md#editor).

| Unreal | Here |
|---|---|
| Outliner with folders | Outliner |
| Content Browser / Drawer | Content Browser, Ctrl+Space |
| Static Mesh, Sound Wave, Texture | files in `assets/` |
| Blueprint with several components | Prefab (`.prefab.ron`): objects with all their settings |
| Details | Details |
| Sequencer | Sequencer |
| Editor Utility, Plugins | not planned; add a panel in `crates/editor` |

## 1. Look and feel
- [x] One theme: font, icons, a colour per kind of thing
- [x] Pictures of the whole window from a terminal (`--ui-screenshot`)
- [x] Panels fold away (Ctrl+Space)
- [ ] Remember panel sizes, open folders and the camera per level
- [ ] Panels you can drag and dock
- [ ] Settings window: text size, mouse speed, key bindings
- [ ] Messages that fade instead of a line in the status bar

## 2. Outliner
- [x] Folders in folders: create, rename, drag into, remove
- [x] Undo puts things back where they were in the list
- [x] Icons, counts, rename with F2 or double-click, right-click menu
- [x] Selecting in the viewport opens the folder and scrolls to it
- [x] Sort loose objects into folders by kind
- [x] Select several (Ctrl, Shift, a box in the viewport) and move or edit them together
- [x] Hide and lock objects while editing, for example the ceiling
- [ ] Drag to change the order

## 3. Content Browser
- [x] Pictures of models, prefabs and textures; waveform and length of sounds
- [x] Folder tree, path on top, search, only one kind, size of the pictures
- [x] Drag into the level, onto the surface under the mouse
- [x] New files show up when you come back to the window
- [ ] Import by dropping files on the window
- [ ] Delete and duplicate files, with a warning if a level uses them
- [ ] "Where is this used?"
- [ ] Favourites and recently used
- [ ] Pictures kept on disk, so big folders show at once
- [ ] Import settings per file: scale, filtering, collision

## 4. Prefabs
- [x] Save one object or a folder as an asset; place it again
- [x] Assets made from the Apartment: walls, floors, doors, lights, sounds
- [ ] Changing a prefab changes the placed ones, except what you changed yourself
- [ ] Open a prefab on its own to edit it
- [ ] Events inside a prefab find their target in the same prefab

## 5. Viewport
- [x] Move, rotate, scale, snapping, fly camera, focus (F)
- [x] Duplicate (Ctrl+D)
- [ ] Alt+drag duplicates; copy and paste between levels
- [x] See the object while dragging it in
- [ ] Turn a dragged object to face out of a wall
- [x] Drop to the floor (End)
- [ ] Snap to surfaces; choose the size of the steps
- [x] Drag a texture onto a wall
- [ ] View from above and the side, wireframe, light only
- [ ] Measure distances

## 6. Details
What can be set on an object has its own plan: [Object settings](OBJECTS.md).
- [x] Sections, name, sound picker, fields of game classes
- [x] Material: texture, tint, tiling, glow
- [ ] Choose objects and events from a list instead of typing names
- [x] Reset any value to its default
- [ ] Copy values to another object
- [x] Search

## 7. Safety
- [x] Undo and redo, also for folders
- [x] Warning before unsaved work is lost
- [x] Autosave and recovery after a crash

## 8. Animation
- [x] Sequencer with keys for objects and bones
- [ ] Camera cuts, events and sounds on the timeline
- [ ] Curve editor, choosing bones in the viewport
- [ ] Animation states as a graph

## 9. Tools
- [ ] Reload models and textures when they change on disk
- [ ] Performance display
- [ ] Walls and rooms by drawing boxes
