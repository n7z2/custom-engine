# Characters

`Pawn`, `Character`, `PlayerController`, in `use ps2_engine::prelude::*`

Three layers, each built on the one before, like in Unreal:

| Here | What it is | Unreal | Unity |
|---|---|---|---|
| `Pawn` | Something that can be told where to go and look | `APawn` | |
| `Character` | A pawn with a capsule that walks, climbs steps, jumps and pushes props | `ACharacter` + `UCharacterMovementComponent` | `CharacterController` |
| `PlayerController` | Reads keyboard and mouse into a pawn, holds the camera | `APlayerController` | |

A monster is a class that requires `Character` (C++: `class Stalker : public
ps2::Character`); it is then sent somewhere with [`nav.move_to`](ActorContext.md#navmove_to)
(and hears how it went in [`on_move_done`](Actor.md#on_move_done)), or steered
frame by frame with [`motion.add_input`](ActorContext.md#motionadd_input). A class
that requires only `Pawn` (C++: `ps2::Pawn`, with `motion`) is told where to go
but moves by your own code.

```rust
#[derive(Component, Default, Serialize, Deserialize)]
#[serde(default)]
#[require(Character)]
pub struct Stalker { /* … */ }
```

Change its walking speed with
[`movement.set_max_walk_speed`](ActorContext.md#movementmax_walk_speed-set_max_walk_speed),
and its other settings in Rust in `on_begin` or any time with
[`ctx.components().get_mut`](ActorContext.md#componentsget_mut):

```rust
let me = ctx.me();
if let Some(mut character) = ctx.components().get_mut::<Character>(me) {
    character.walk_speed = 4.0;
}
```

## Pawn

`#[derive(Component, Default)]`. What to do this frame; the `Character` (or your
own code) carries it out.

| Field | Type | What it does |
|---|---|---|
| `movement` | `Vec3` | Where to walk this frame, in world space; length 0 to 1 is part of full speed. The movement inputs of the frame added up ([`motion.add_input`](ActorContext.md#motionadd_input), the player's keys, a [`nav`](ActorContext.md#nav) move); used up and set back to zero after each frame's movement |
| `run` | `bool` | Use `run_speed` instead of `walk_speed` |
| `jump` | `bool` | Set to jump; cleared once handled |
| `yaw` | `f32` | Where it looks, sideways, in radians. 0 is -Z |
| `pitch` | `f32` | Where it looks, up and down, in radians |

**Example**
```rust
let me = ctx.me();
if let Some(mut pawn) = ctx.components().get_mut::<Pawn>(me) {
    pawn.run = true;
    pawn.jump = true;
}
```

**Unreal:** `AddMovementInput`, `Jump()`, `AddControllerYawInput`

## Character

Requires `Pawn`. All sizes in metres, speeds in metres per second.

| Field | Type | What it does |
|---|---|---|
| `walk_speed` | `f32` | Full speed; also [`movement.max_walk_speed`](ActorContext.md#movementmax_walk_speed-set_max_walk_speed) |
| `run_speed` | `f32` | |
| `face_movement` | `bool` | Turns to face where it walks; otherwise faces `Pawn::yaw` |
| `turn_speed` | `f32` | How fast it turns to face where it walks |
| `radius` | `f32` | Of the capsule |
| `height` | `f32` | Of the capsule |
| `eye_height` | `f32` | Where it sees from, for [`can_see`](ActorContext.md#can_see) and the player's view |
| `step_height` | `f32` | Tallest ledge walked up without jumping |
| `max_slope_degrees` | `f32` | Steeper is a wall |
| `jump_height` | `f32` | |
| `gravity` | `f32` | |
| `push_force` | `f32` | How hard it pushes physics props, in newtons |
| `step_volume` | `f32` | Loudness of its footsteps; the floor decides the sound |

**Unreal:** `MaxWalkSpeed`, `CapsuleRadius`, `MaxStepHeight`, `WalkableFloorAngle`, `JumpZVelocity`

## PlayerController

Marks the character the player controls; there's one, the **Player** object
placed in the level. Find it with [`ctx.world().player_pawn()`](ActorContext.md#worldplayer_pawn).

| Field | Type | What it does |
|---|---|---|
| `view` | `ViewMode` | `ViewMode::FirstPerson` or `ViewMode::ThirdPerson` |
| `distance` | `f32` | Camera distance in third person |
| `mouse_sensitivity` | `f32` | |
| `reach` | `f32` | How far away things can be used with E |

**Example**
```rust
if let Some(player) = ctx.world().player_pawn() {
    if let Some(mut controller) = ctx.components().get_mut::<PlayerController>(player) {
        controller.view = ViewMode::ThirdPerson;
    }
}
```

**Unreal:** `APlayerController`, `SpringArm->TargetArmLength`
