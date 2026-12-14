# Vhs

`VhsLook`, `Vhs`, in `use ps2_engine::prelude::*`

The look of a VHS tape: colour that smears sideways, lines that wobble, a band of
bad tracking, snow and scanlines, with "REC", a label, the date, a running clock
and a battery written on top. For *DEADCAM*-style camcorder footage and security
cameras.

- **Security cameras** have it under **Details > Camera > VHS look**. Writing of your own
  over their picture is made by game code with
  [`widgets.create_on_camera`](ActorContext.md#widgetscreate_on_camera) (see [Widget](Widget.md)).
- **The player's view**: [`ctx.screen().set_vhs`](ActorContext.md#screenset_vhs).
  The look and its writing are part of the 3D picture (a post-process on the
  camera, as Unreal's run before the upscale), so at a low render scale the
  writing's pixels are big too, as if on the tape; screen widgets stay sharp over it.
- **Any other camera** in your own code: insert `Vhs(look)` on it.

**Unity:** post-processing Volume + a Canvas · **Unreal:** post-process material +
UMG widget

## VhsLook

### Ready-made looks

| Syntax | Looks like |
|---|---|
| `VhsLook::camcorder()` | A home video camera: colour, REC, date, clock, battery |
| `VhsLook::security()` | A security camera: almost grey, grainy, "CAM 1", clock |
| `VhsLook::old_tape()` | A worn-out tape being played: heavy tracking trouble, "PLAY" |

`VhsLook::default()` is the camcorder.

### Fields

Amounts go from 0 (none) to 1.

| Field | Type | What it does |
|---|---|---|
| `scanlines` | `f32` | Dark lines between the bright ones, darker corners |
| `noise` | `f32` | Snow |
| `bleed` | `f32` | How far colour smears to the side |
| `wobble` | `f32` | Lines that sit a little off and sway |
| `tracking` | `f32` | A band of bad tracking that rolls down the picture |
| `colour` | `f32` | 0 is black and white |
| `rec` | `bool` | "REC" with a blinking red dot, top right |
| `label` | `String` | Top left, such as "CAM 2". Empty for none |
| `date` | `String` | Bottom left, shown as written: "OCT. 31 1998" |
| `clock` | `String` | Under the date, counting up from this time: "03:14:00". Empty for none |
| `battery` | `bool` | A battery, bottom right |

**Example**
```rust
let look = VhsLook {
    label: "TAPE 3".into(),
    date: "OCT. 31 1998".into(),
    clock: "23:58:00".into(),
    ..VhsLook::old_tape()
};
ctx.screen().set_vhs(Some(look));
```

### clock_at

**Syntax**
```rust
look.clock_at(seconds: f32) -> Option<String>
```
What the clock shows `seconds` after it started: `"23:58:05"`. `None` without a
clock.

## Vhs

**Syntax**
```rust
commands.entity(camera).insert(Vhs(VhsLook::security()));
```
A component for any camera: its picture gets the look. Remove it to take the look
off.

## Where things go

The writing has a fixed layout for now: label top left, REC top right, clock and
date bottom left, battery bottom right. Text is a 28th of the picture's height at any
size or render scale, so it keeps its share of the screen (never under 8 px).
