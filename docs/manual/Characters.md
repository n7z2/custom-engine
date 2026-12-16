# Characters

`Pawn`, `Character`, `PlayerController`, in `use nos_engine::prelude::*`

Three layers, each built on the one before, like in Unreal:

| Here | What it is | Unreal | Unity |
|---|---|---|---|
| `Pawn` | Something that can be told where to go and look | `APawn` | |
| `Character` | A pawn with a capsule that walks, climbs steps, jumps and pushes props | `ACharacter` + `UCharacterMovementComponent` | `CharacterController` |
| `PlayerController` | Marks the player's pawn; turns its look with the mouse and holds the camera on its arm | `APlayerController`, `USpringArmComponent` | |

A monster is a class that requires `Character` (C++: `class Stalker : public
nos::Character`); it is then sent somewhere with [`nav.move_to`](ActorContext.md#navmove_to)
(and hears how it went in [`on_move_done`](Actor.md#on_move_done)), or steered
frame by frame with [`motion.add_input`](ActorContext.md#motionadd_input). A class
that requires only `Pawn` (C++: `nos::Pawn`, with `motion`) is told where to go
but moves by your own code.

```rust
#[derive(Component, Default, Serialize, Deserialize, ClassFields)]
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
| `movement` | `Vec3` | Where to walk this frame, in world space; length 0 to 1 is part of full speed. The movement inputs of the frame added up ([`motion.add_input`](ActorContext.md#motionadd_input), a [`nav`](ActorContext.md#nav) move); used up and set back to zero after each frame's movement |
| `jump` | `bool` | Set to jump ([`movement.jump`](ActorContext.md#movementjump)); cleared by the next movement, jumped or not |
| `yaw` | `f32` | Where it looks, sideways, in radians. 0 is -Z |
| `pitch` | `f32` | Where it looks, up and down, in radians |

**Example**
```rust
let me = ctx.me();
if let Some(mut pawn) = ctx.components().get_mut::<Pawn>(me) {
    pawn.jump = true;
}
```

**Unreal:** `AddMovementInput`, `Jump()`, `GetControlRotation`, `AddControllerYawInput`

## Character

Requires `Pawn`. All sizes in metres, speeds in metres per second.

| Field | Type | What it does |
|---|---|---|
| `walk_speed` | `f32` | Full speed; also [`movement.max_walk_speed`](ActorContext.md#movementmax_walk_speed-set_max_walk_speed). Running is a game setting it higher |
| `face_movement` | `bool` | Turns to face where it walks; otherwise faces `Pawn::yaw`. True as it starts, false for the player; also [`movement.orient_to_movement`](ActorContext.md#movementorient_to_movement-set_orient_to_movement) |
| `turn_speed` | `f32` | How fast it turns to face where it walks |
| `radius` | `f32` | Of the capsule |
| `height` | `f32` | Of the capsule |
| `eye_height` | `f32` | Where it sees from, for [`sight`](ActorContext.md#sight) and the player's view |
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

The engine reads no keys for it and doesn't turn its view with the mouse: looking,
walking, running, jumping and the view are the game's (see [the player's
controls](#the-players-controls) below). The mouse's sensitivity is the game's too,
the value it binds the mouse to its look action with.

| Field | Type | What it does |
|---|---|---|
| `arm_length` | `f32` | How far behind the eyes the view is, in metres: 0 is first person; also [`camera.set_arm_length`](ActorContext.md#cameraarm_length-set_arm_length) |
| `view_pitch_min`, `view_pitch_max` | `f32` | How far down and up it can look, in radians (-89.9° to 89.9° unless set); also [`camera.set_view_pitch_limits`](ActorContext.md#cameraview_pitch_min-view_pitch_max-set_view_pitch_limits) |

**Example**
```rust
if let Some(player) = ctx.world().player_pawn() {
    if let Some(mut controller) = ctx.components().get_mut::<PlayerController>(player) {
        controller.arm_length = 0.0;
    }
}
```

**Unreal:** `APlayerController`, `SpringArm->TargetArmLength`, the player camera
manager's `ViewPitchMin` / `ViewPitchMax`

## The player's controls

A class on the **Player** object binds the keys and the mouse to [input
actions](ActorContext.md#inputbind_key) and turns them into looking and movement, as
in Unreal's templates (`IA_Look`, `IA_Move`, `IA_Jump` handled in the character's
`SetupPlayerInputComponent`). The Apartment's `PlayerCharacter`
(`test_level/src/PlayerCharacter.cpp`) is this in C++; in Rust:

```rust
#[derive(Component, Serialize, Deserialize, ClassFields)]
#[serde(default)]
#[require(Character)]
struct PlayerControls {
    walk_speed: f32,
    run_speed: f32,
    arm_length: f32,
    look_sensitivity: f32, // radians a pixel, 0.0025
    invert_look: bool,
    #[serde(skip)]
    third_person: bool,
}

impl Actor for PlayerControls {
    fn on_begin(&mut self, ctx: &mut ActorContext) {
        // The mouse's movement times the sensitivity; inverted, its y the other way.
        let up = if self.invert_look { -self.look_sensitivity } else { self.look_sensitivity };
        ctx.input().bind_key("Player", "Look", MouseAxis::XY, Vec3::new(self.look_sensitivity, up, 0.0));
        ctx.camera().set_view_pitch_limits(-1.45, 1.45);
        ctx.input().bind_key("Player", "Move", KeyCode::KeyW, Vec3::Y);
        ctx.input().bind_key("Player", "Move", KeyCode::KeyS, Vec3::NEG_Y);
        ctx.input().bind_key("Player", "Move", KeyCode::KeyD, Vec3::X);
        ctx.input().bind_key("Player", "Move", KeyCode::KeyA, Vec3::NEG_X);
        ctx.input().bind_key("Player", "Jump", KeyCode::Space, Vec3::X);
        ctx.input().bind_key("Player", "Run", KeyCode::ShiftLeft, Vec3::X);
        ctx.input().bind_key("Player", "View", KeyCode::KeyV, Vec3::X);
        ctx.input().add_context("Player", 0, true);
        ctx.movement().set_max_walk_speed(self.walk_speed);
        ctx.camera().set_arm_length(0.0);
        ctx.movement().set_orient_to_movement(false);
    }

    fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
        // The mouse turns the view.
        let turn = ctx.input().action_value("Look");
        ctx.motion().add_yaw_input(turn.x);
        ctx.motion().add_pitch_input(turn.y);
        // Walk the way the view faces, kept level.
        let wish = ctx.input().action_value("Move");
        let look = ctx.motion().control_rotation();
        let forward = (look * Vec3::NEG_Z).with_y(0.0).normalize_or_zero();
        let right = (look * Vec3::X).with_y(0.0).normalize_or_zero();
        ctx.motion().add_input(forward, wish.y);
        ctx.motion().add_input(right, wish.x);
        if ctx.input().action_started("Jump") {
            ctx.movement().jump();
        }
        // Running is walking faster.
        let speed = if ctx.input().is_action_down("Run") { self.run_speed } else { self.walk_speed };
        ctx.movement().set_max_walk_speed(speed);
        if ctx.input().action_started("View") {
            self.third_person = !self.third_person;
            let arm = if self.third_person { self.arm_length } else { 0.0 };
            ctx.camera().set_arm_length(arm);
            ctx.movement().set_orient_to_movement(self.third_person);
        }
    }
}
```

Setting the speed every frame, as here, overrides any other code's change to it;
the Apartment's sets it only as Run goes down and up, as Unreal's templates do.

**Unreal:** the Third Person template's `BP_ThirdPersonCharacter` (Look with
`AddControllerYawInput` / `AddControllerPitchInput` from `Mouse XY 2D-Axis`, Move with
`GetControlRotation` and `AddMovementInput`, Jump / StopJumping, a sprint
setting `MaxWalkSpeed`, the camera boom's `TargetArmLength`,
`bOrientRotationToMovement`) · **Unity:** the Starter Assets'
`ThirdPersonController`
