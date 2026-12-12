# Working on this repo

PS2-style game engine on Bevy 0.16 (`crates/ps2_engine`) with an egui
editor (`crates/editor`). See README.md for features and layout.

## Session rules
- Follow [docs/RULES.md](docs/RULES.md): nothing in a level hard-coded, engine /
  editor / game kept separate, tested, checked by eye, PS2 look, credited assets,
  and every function game code can call documented in `docs/manual`; the test
  level in its own `test_level/` folder that the engine never mentions.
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
- Engine features go in `ps2_engine` as a plugin per module; editor-only UI
  goes in `crates/editor`.
- Assets live in `assets/` at the repo root (`ASSET_DIR` = `../../assets`
  relative to each crate).
