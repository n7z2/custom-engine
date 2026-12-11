# custom-engine (working title)

A game engine for **PS2-era looking first / third person games**, built on
[Bevy](https://bevyengine.org) (Rust), with an **Unreal-style editor**.

> Status: day-one scaffold. It is written against **Bevy 0.16 / bevy_egui 0.34**
> but has **not been compiled yet**. Expect a round of small API fixes on the
> first `cargo build` (see "First build" below).

## What's in it

| Feature | Where | Notes |
|---|---|---|
| Per-vertex (Gouraud) lighting | `ps2_engine/src/render/` | Custom WGSL material; up to 8 dynamic point lights + sun + ambient evaluated per vertex |
| Baked lighting in vertex colours | `render/` + `bake.rs` | Uses `COLOR_0` from Blender **or** the in-engine baker (sun + point light shadows + AO via ray casts) |
| Dynamic shadows | `shadows.rs` | Blob shadows ray-cast to the ground and aligned to its normal (the classic PS2 approach) |
| PS2 framebuffer look | `render/` | 640x448 render target, nearest upscale, RGB555 colour quantisation, 4x4 Bayer dither, per-vertex fog, no MSAA, no tonemapping |
| Blender import | glTF (`.glb`) | `StandardMaterial`s are auto-converted to the PS2 material, textures forced to nearest |
| Skeletal animation | `anim/mod.rs` | `AnimatedModel` loads every clip in a glTF by name; `PlayAnimation` cross-fades |
| Mixamo import | `tools/blender/mixamo_to_glb.py` | Merges a character + any number of animation FBXs into one `.glb` with named clips |
| Sequencer | `anim/sequence.rs` + editor | Object & bone transform tracks, keyframes, scrub/play, save/load RON, convert to `AnimationClip` |
| Bake clip → editable keys | `SkeletonBakeJob` | "Bake to control rig": samples a clip per frame into one track per bone, then you hand-edit on the timeline |
| Video textures | `video.rs` | `VideoScreen` on any mesh (e.g. a TV). Test pattern built in; real files with `--features video-ffmpeg` |
| First / third person controller | `player.rs` | Capsule that slides along walls, walks slopes, climbs steps and jumps. V toggles view, camera boom pulls in on walls |
| Collision | `physics.rs` | `avian3d`. Level meshes get exact static colliders automatically while playing. Crates, barrels and any object with **Physics** on fall and can be pushed |
| Editor | `crates/editor` | Toolbar (Play/Stop/Bake), Outliner, Details / World Settings, Content Browser, Sequencer, game-res viewport with UE-style RMB fly cam |

## Layout

```
Cargo.toml                 workspace
crates/ps2_engine/         runtime (use this from your game)
  src/render/              PS2 material + shader, render target, glTF conversion
  src/bake.rs              vertex light baker
  src/shadows.rs           blob shadows
  src/video.rs             video textures
  src/anim/                glTF/Mixamo animation, sequencer, clip baking
  src/physics.rs           level collision (avian3d)
  src/player.rs            FPS / TPS controller
  src/demo.rs              test level
  examples/third_person.rs standalone game (no editor)
crates/editor/             the editor app
assets/                    models/ videos/ textures/ sequences/
tools/blender/             Blender helper scripts
docs/ROADMAP.md            what to build next + extra feature ideas
```

## Getting started

### 1. Install Rust and system deps

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
# Debian/Ubuntu (WSL included):
sudo apt install pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
```

**WSL note:** under WSL the editor renders on the **CPU** (llvmpipe): Ubuntu's
Mesa has no Vulkan-on-D3D12 driver. Use WSL for coding, Windows for testing.

### Windows (real GPU)

1. `winget install Rustlang.Rustup` (or rustup-init.exe from rustup.rs).
2. Visual Studio (Build Tools or Community) with **Desktop development with
   C++**, including the **MSVC x64/x86 build tools** and a **Windows SDK**.
3. Clone and run:
   ```powershell
   git clone https://github.com/n7z2/custom-engine.git
   cd custom-engine
   .\run
   ```
   The first build takes 10 to 15 minutes.

If linking fails with `LNK1104: cannot open file 'msvcrt.lib'`, either add
the MSVC build tools and Windows SDK components in the Visual Studio
Installer, or run cargo from **Developer PowerShell for VS**. The second fix
covers Visual Studio versions newer than Rust's auto-detection.

Day to day, keep the repo on a Windows drive (e.g. `D:\code\custom-engine`,
which WSL sees as `/mnt/d/code/custom-engine`). Both sides then share the same
files, so there's nothing to push or pull between coding and testing:

| | Windows terminal | WSL terminal |
|---|---|---|
| Editor | `.\run` | `./run.sh` |
| Game, no editor | `.\run game` | `./run.sh game` |
| Unit tests | `.\run test` | `./run.sh test` |

`./run.sh` starts the *Windows* build from WSL. `./run.sh wsl` builds and runs
the editor inside WSL instead (CPU rendering, needs the apt packages above); its
build goes to `~/.cargo-target`, apart from the Windows one.

### 2. Run

```bash
cargo run -p editor                             # the editor
cargo run --example third_person                # the game, no editor
```

The first build takes a few minutes (Bevy is big); after that it's quick.

### 3. Import from Blender

1. Model low-poly, with **enough vertices where you want lighting detail**.
   Vertex lighting can only change at vertices.
2. Optional: bake lighting into a **Color Attribute** in Blender (Cycles →
   Bake → target *Active Color Attribute*). The engine treats vertex colours
   as baked light. Or just mark the object *Static* in the editor and press
   **Bake Lighting**.
3. File → Export → glTF 2.0 (`.glb`) into `assets/models/`.
4. In the editor: Content Browser → Refresh → **Place static** (level) or
   **Place animated** (characters).

### 4. Mixamo

```bash
blender --background --python tools/blender/mixamo_to_glb.py -- \
  ~/Downloads/ybot.fbx ~/Downloads/idle.fbx ~/Downloads/run.fbx \
  -o assets/models/ybot.glb
```

Place it as *animated*. Its clips show up in the Details panel with **Play**
and **Bake → Sequencer** buttons.

### 5. Video on a TV

The demo level has a TV showing a test pattern. For real video:

```bash
sudo apt install libavcodec-dev libavformat-dev libavutil-dev libswscale-dev libavdevice-dev clang
cargo run -p editor --features video-ffmpeg
```

Drop an `.mp4`/`.webm` in `assets/videos/`, then Content Browser → **Place TV**.

## Editor controls

| | |
|---|---|
| RMB + WASD / Q E | fly (scroll = speed, Shift = fast) |
| File menu | New Empty / New Demo / Open Level / Save (Ctrl+S) / Save As. Levels live in `assets/levels/*.level.ron`, and the last one reopens on startup |
| Details → Physics | make an object fall and be pushable while playing, and set its mass. Stop puts it back |
| Add menu | cube, plane, sphere, crate, barrel, point light, TV, player, empty |
| Click / Alt+click | select object / exact mesh |
| W / E / R | move / rotate / scale gizmo (toolbar: World/Local, Snap) |
| F | focus selection |
| Delete | delete selection |
| Ctrl+Z / Ctrl+Y (or Ctrl+Shift+Z) | undo / redo (also in the Edit menu) |
| ▶ Play | play in the editor viewport. WASD, Shift run, Space jump, mouse, **V** first/third person, **Esc** stop |
| Sequencer | select an object → move it → ◆ Key selected → move the playhead → repeat |

## First build: expect small fixes

Without a compiler on hand, the code was written against the APIs as of
Bevy 0.16. The likely places for a mismatch are the newest APIs:
`MeshRayCast` settings, `ChildOf` / `Children` helpers, `bevy_egui` 0.34's
`EguiContextPass`, and the curve/`animated_field!` APIs in `sequence.rs`.
Compiler errors there should all be quick renames.

## Long-term plan

This is a **multi-month project**, built up in small, steady steps rather
than in one big push. The full feature list lives in
[`docs/ROADMAP.md`](docs/ROADMAP.md); progress is tracked there by ticking
checkboxes.

### How work is paced

* **One small, self-contained task per session.** Pick the next unticked
  item in the roadmap (or a piece of one), finish it, commit it.
* **Keep each session light.** Aim to use well under half of a day's
  AI-assistant budget (around 40%) per day, so there's always room for
  follow-ups, bug fixes and questions.
* **Leave the repo working at the end of every session.** It should build,
  and the roadmap and session log should be updated, so the next session can
  start cold without re-reading everything.
* **Prefer depth over breadth.** Finishing one feature properly beats
  starting three.

### Upcoming milestones (optional, in suggested order)

| # | Milestone | Size |
|---|---|---|
| 1 | First successful build + fix Bevy API drift | 1 session |
| 2 | Click-to-select in the viewport + move/rotate/scale gizmo | 1–2 sessions |
| 3 | Save / load levels (`.scn.ron`) | 1–2 sessions |
| 4 | Undo / redo in the editor (done) | 1 session |
| 5 | Physics + proper character controller (`avian3d`) (done) | 2 sessions |
| 6 | Two-bone IK + control rig controls in the sequencer | 2–3 sessions |
| 7 | Bezier curve editor for keys | 2 sessions |
| 8 | Animation state machine (idle / walk / run blending) | 2 sessions |
| 9 | Projected character shadows | 1–2 sessions |
| 10 | PS2 look toggles (bloom, interlace, palettes, vertex jitter) | 1 session each |
| 11 | Fixed / rail cameras + trigger volumes | 2 sessions |
| 12 | Video audio + faster frame upload | 1–2 sessions |
| 13 | Level streaming / texture streaming | 2–3 sessions |
| 14 | Packaging a standalone game build | 1 session |

Everything past milestone 1 is optional and can be reordered.
[`docs/SESSION_LOG.md`](docs/SESSION_LOG.md) records what each session did
and what's next.

## Why Bevy (and alternatives)

**Bevy (chosen):** Rust ECS that is fast and modular. It has a strong renderer
you can fully override (custom WGSL materials, render graph), glTF + skeletal
animation built in, hot reloading and good docs. The catch is that it has
**no official editor yet**, which is why this repo builds one with egui. Bevy
also makes breaking API changes every ~3 months, so pin versions and upgrade
on purpose.

Alternatives worth knowing:

* **Fyrox** (Rust) already ships an editor with an animation editor and
  scene tools. It's closer to "Unity in Rust" out of the box, but has a
  smaller community.
* **Godot 4** (C++/GDScript/C#) gives you a mature editor, animation tracks
  and good FBX/glTF import today. It's a great choice if the editor matters
  more than owning the engine. A PS2 look is a shader away (vertex lighting is
  a built-in material option).
* **C++ custom** (SDL3 + bgfx or Vulkan, Dear ImGui docking, ozz-animation,
  ufbx for direct FBX/Mixamo import) gives total control and is closest to
  Unreal's architecture, but takes far more work.

Useful Bevy crates to add as the project grows: `bevy-inspector-egui` (reflection-driven Details
panel), `egui_dock` (dockable/tabbed panels like UE), `transform-gizmo-bevy`
(viewport move/rotate/scale gizmo), `bevy_kira_audio` (audio), `leafwing-input-manager`
(input mapping and gamepads).
