#include "PlayerCharacter.h"

void PlayerCharacter::on_begin() {
    // The keys of its actions are the project's ("Player" in Project Settings >
    // Input); the engine has turned that context on as play started.
    camera.set_view_pitch_limits(pitch_min, pitch_max);
    movement.set_max_walk_speed(walk_speed);
    use_view();
}

void PlayerCharacter::on_tick(float) {
    // The view turns first, so walking goes where it faces now.
    // Look's value is how far the mouse moved, y up; inverted, y down.
    ps2::Vec3 turn = input.action_value("Look") * look_sensitivity;
    motion.add_yaw_input(turn.x);
    motion.add_pitch_input(invert_look ? -turn.y : turn.y);

    // Ahead and right of where the player looks, kept level.
    ps2::Quat look = motion.control_rotation();
    ps2::Vec3 ahead = look * ps2::Vec3(0.0f, 0.0f, -1.0f);
    ps2::Vec3 right = look * ps2::Vec3::unit_x();
    ahead = ps2::Vec3(ahead.x, 0.0f, ahead.z).normalized();
    right = ps2::Vec3(right.x, 0.0f, right.z).normalized();
    ps2::Vec3 move = input.action_value("Move");
    if (move != ps2::Vec3::zero()) {
        motion.add_input(ahead, move.y);
        motion.add_input(right, move.x);
    }

    // Only as Run goes down and up, so other code can still slow the player.
    if (input.action_started("Run")) movement.set_max_walk_speed(run_speed);
    if (input.action_completed("Run")) movement.set_max_walk_speed(walk_speed);
    if (input.action_started("Jump")) movement.jump();
    // The mouse is taken as play starts; the engine frees it for no key itself.
    if (input.action_started("FreeMouse")) input.set_mouse_captured(false);
    if (input.action_started("TakeMouse")) input.set_mouse_captured(true);
    if (input.action_started("SwitchView")) {
        third_person = !third_person;
        use_view();
    }
}

void PlayerCharacter::use_view() {
    camera.set_arm_length(third_person ? arm_length : 0.0f);
    movement.set_orient_to_movement(third_person);
}
