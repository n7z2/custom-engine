# Rendering

Goal: the PS2 look (rule 6) with control over every light, and the settings a
mainstream engine gives a game's rendering. How it's shown in the editor (view modes
such as Wireframe and Lighting Only) is in [EDITOR.md](EDITOR.md) 2.

What there is: placed point, tube and spot lights baked into the vertices with soft
shadows and a bounce, a flashlight, 960×672 at 16-bit colour with dithering and fog,
textures with mipmaps.

## 1. Light
- [x] Placed point, tube and spot lights, baked with soft shadows and a bounce
- [x] Flashlight; baked light on moving things
- [ ] More than 8 dynamic lights: the nearest per object
- [ ] Dynamic lights don't shine through walls
- [ ] Baked light saved with the level, so it opens at once
- [ ] Character shadows projected on the floor
- [ ] Shadows from moving lights (the flashlight) on the world, the PS2 way
- [ ] Light changed from code while playing: colour, brightness, on and off
      (`set_light`, rule 13)
## 2. Surfaces
- [x] Textures with mipmaps, tiling, glow
- [ ] Smooth texture filtering as well as blocky: a switch for the whole game and per material (the Xbox / PC look of 2005, like *Indigo Prophecy*)
- [ ] Material settings in the editor: texture, tint, tiling, glow, transparency
- [ ] Sphere-map reflections, wet floors
- [ ] Decals: blood, dirt, posters
- [ ] PBR-style textures as a switch (rule 6): normal, roughness and metal maps
      from Blender, lit by the same lights, off by default, to compare a more
      modern surface with the plain PS2 one in the same level
## 3. Air and weather
- [ ] Particles: dust, smoke, sparks, breath
- [ ] Rain on windows and outside (its sound is there)
- [ ] Sky dome, lightning
- [ ] Water
## 4. Old hardware
- [x] 960x672, 16-bit colour, dithering, fog
- [ ] Switches: vertex jitter, affine textures, palettes, interlacing
- [ ] Glow and blur the PS2 way
- [ ] Lightmaps for big flat surfaces
## 5. Big levels
- [ ] Level of detail, distance culling
- [ ] Streaming of textures and level parts
- [ ] Sub-levels loaded and unloaded by volumes or code (Unreal's Level Streaming),
      later a world in cells (World Partition)
- [ ] Occlusion: rooms and portals, so what's behind walls isn't drawn
## 6. Settings for players
- [ ] Quality levels (Unreal's Scalability): draw distance, effects, shadows
- [ ] Resolution, window or full screen, frame limit, brightness (gamma)
- [ ] Changed from the game's options menu through code, saved
