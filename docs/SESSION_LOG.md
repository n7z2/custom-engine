# Session log

One short entry per work session, newest first. Keep each entry to a few
lines: what was done, what's broken or unverified, and the next step.

---

## 2026-11-23: Session 2, first build

**Done**
- Installed Rust 1.100 + pkg-config, libasound2-dev, libudev-dev, libxkbcommon-x11-0.
- Workspace compiles with 0 errors on the first try; fixed all warnings.
- Editor launches in WSLg: window opens, PS2 shader compiles at runtime,
  vertex light bake runs (11 meshes / 3961 verts / ~1.3 s).

**Unverified / issues**
- WSL renders on **llvmpipe (CPU)**, not the RTX 4070 Ti: Ubuntu's Mesa has
  no Dozen (Vulkan-on-D3D12) driver. `WGPU_BACKEND=gl GALLIUM_DRIVER=d3d12`
  reaches the GPU but fails (X11 surface incompatible; Bevy GPU culling
  compute shader unsupported on GL).
- Visual output not yet checked by eye (lighting, dither, fog, TV, blob shadow).
- No audio device in WSL (harmless warning).

**Next**
- Decide GPU route: build natively on Windows (recommended for real GPU)
  or keep WSL + CPU rendering for now.
- Visually check the demo level; add a screenshot key / `--screenshot` flag.
- Then milestone 2: viewport click-select + gizmo.

---

## 2026-11-22: Session 1, scaffold

**Done**
- Cargo workspace: `ps2_engine` runtime + `editor` app.
- Vertex-lit PS2 material (WGSL), baked vertex-colour lighting, in-engine
  baker (sun / point lights / AO), blob shadows, 640x448 render target,
  16-bit colour + dither, per-vertex fog.
- glTF import with automatic material conversion, `AnimatedModel` clip
  playback, Mixamo → glb Blender script.
- Sequencer data model + editor timeline, clip → per-bone key baking.
- Video textures (test pattern, FFmpeg feature).
- FPS/TPS controller, demo level, standalone example.
- README, ROADMAP.

**Unverified**
- Not compiled yet (no Rust toolchain on the machine). Written against
  Bevy 0.16 / bevy_egui 0.34.

**Next**
- Milestone 1: install Rust + system deps, `cargo build`, fix API drift,
  run the editor and check the demo level renders.
