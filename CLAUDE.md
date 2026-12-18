# Working on this repo

Nostic Engine: a PS2-style game engine on Bevy 0.16 (`crates/nos_engine`) with an egui
editor (`crates/editor`). See README.md for features and layout.

## Session rules
- Follow [docs/RULES.md](docs/RULES.md): nothing in a level hard-coded, engine /
  editor / game kept separate, tested, checked by eye, PS2 look, credited assets,
  and every function game code can call documented in `docs/manual` (for now: one line
  in `docs/DOCS_TODO.md`, the pages written in the last roadmap item); Blender settings
  in `docs/blender_guide.md` updated with any change to how models are used (for now:
  also a line in `docs/DOCS_TODO.md`); the test
  level in its own `test_level/` folder that the engine never mentions; every game
  code function also callable from C++ (rule 11), the test level's classes being C++;
  built and tested only with the Windows toolchain (Windows `cargo.exe`, fine to start
  from WSL2), never WSL2's Linux cargo (rule 12); the engine only gives general
  building blocks and every game mechanic (pick up, inventory, keys, flashlight,
  what E does) is game code in `test_level/`, built from them (rule 13); a new
  engine function is modelled on what Unreal (or Unity, Godot) gives for the same
  need, kept as general and named for what it does (rule 14); the editor
  works the way Unreal 5.8 users expect (docking, dropdowns with radio buttons,
  shortcuts) but has its own panel names, layout and look, never Unreal's; core
  first, extras later (rule 15).
- This is a long-term project. Each session does **one small task**: the
  next unticked item in `docs/ROADMAP.md`, or a part of one. Don't start
  extra features unasked.
- Keep sessions light (about 40% of the user's daily usage at most). Read
  only the files the task needs. Avoid repo-wide sweeps and subagents unless
  asked.
- Start by reading the newest entry in `docs/SESSION_LOG.md`.
- End by: making sure it builds (`cargo build`), ticking the roadmap item,
  adding a short SESSION_LOG entry (done / unverified / next), and
  committing. Push only when asked.

## Conventions
- Bevy version is pinned in the workspace `Cargo.toml`; upgrade on purpose,
  as its own task.
- Engine features go in `nos_engine` as a plugin per module; editor-only UI
  goes in `crates/editor`.
- A game's assets live in `assets/` next to its `project.ron` (`ASSET_DIR` =
  `assets`, in the folder `--project` opens): the Apartment's in `test_level/assets/`.
- Engine and editor are checked with `cargo build`/`test` at the root, always with
  the Windows `cargo.exe` (as in `run.cmd`; starting it from the WSL2 shell is fine),
  never WSL2's Linux `cargo` (rule 12).
