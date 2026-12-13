# Sound

`SoundSource`, `SoundPlace`, `Attenuation`, in `use ps2_engine::prelude::*`

Most sounds need no code: place them in the level, or play a file chosen in
Details with [`ctx.sound().play`](ActorContext.md#soundplay). These types are for
playing a sound with your own settings through
[`ctx.sound().play_with`](ActorContext.md#soundplay_with).

**Unity:** `AudioSource` · **Unreal:** `USoundBase` + `USoundAttenuation`

## SoundSource

The settings of one sound. The same ones as **Details > Sound** of a placed sound.

### once

**Syntax**
```rust
SoundSource::once(sound: impl Into<String>) -> SoundSource
```
Plays once, a little louder or softer and higher or lower each time.

### ambient

**Syntax**
```rust
SoundSource::ambient(sound: impl Into<String>) -> SoundSource
```
Loops and fades in, on the Ambience group. For rain, hum and wind.

### Fields

| Field | Type | What it does |
|---|---|---|
| `sound` | `String` | A file in `assets/`, or a folder: then a random one from it each time |
| `volume` | `f32` | 1 is as recorded |
| `pitch` | `f32` | 1 is as recorded; also the speed |
| `vary_volume`, `vary_pitch` | `f32` | Random difference each time: 0.1 is up to 10% |
| `looping` | `bool` | |
| `pause` | `[f32; 2]` | Silence between repeats, random between these, in seconds |
| `auto_play` | `bool` | Starts when play starts (placed sounds) |
| `fade` | `f32` | Seconds to fade in and out |
| `bus` | `SoundBus` | Volume group: `Effects`, `Ambience`, `Music`, `Voice`, `Interface` |
| `attenuation` | `Option<Attenuation>` | How far it carries; `None` is equally loud everywhere |

**Example**
```rust
let mut sound = SoundSource::once(&self.whisper);
sound.volume = 0.5;
sound.bus = SoundBus::Voice;
ctx.sound().play_with(sound, SoundPlace::Everywhere);
```

## SoundPlace

Where a sound comes from.

| Value | Where |
|---|---|
| `SoundPlace::Everywhere` | Nowhere in particular: music, a voice in your head |
| `SoundPlace::At(Vec3)` | A point in the level |
| `SoundPlace::On(Entity)` | Follows an object |

**Unreal:** `PlaySound2D`, `PlaySoundAtLocation`, `SpawnSoundAttached`

## Attenuation

How far a sound carries.

| Field | Type | What it does |
|---|---|---|
| `shape` | `SoundShape` | Full volume inside it: `Sphere { radius }` or `Box { size }` |
| `falloff` | `f32` | Metres from the shape's edge to silence |
| `curve` | `FalloffCurve` | `Linear`, `Natural` (most things) or `Steep` (small sounds) |
| `through_walls` | `f32` | How much gets through walls and closed doors, 0 to 1 |

**Unreal:** Sound Attenuation settings
