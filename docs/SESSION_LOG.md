# Session log

One short entry per work session, newest first. Keep each entry to a few
lines: what was done, what's broken or unverified, and the next step.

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
