# Rendering

Goal: the PS2 look with control over every light.

## 1. Light
- [x] Placed point, tube and spot lights, baked with soft shadows and a bounce
- [x] Flashlight; baked light on moving things
- [ ] More than 8 dynamic lights: the nearest per object
- [ ] Dynamic lights don't shine through walls
- [ ] Baked light saved with the level, so it opens at once
- [ ] Character shadows projected on the floor
## 2. Surfaces
- [x] Textures with mipmaps, tiling, glow
- [ ] Smooth texture filtering as well as blocky: a switch for the whole game and per material (the Xbox / PC look of 2005, like *Indigo Prophecy*)
- [ ] Material settings in the editor: texture, tint, tiling, glow, transparency
- [ ] Sphere-map reflections, wet floors
- [ ] Decals: blood, dirt, posters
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
