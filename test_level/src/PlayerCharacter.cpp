#include "PlayerCharacter.h"

void PlayerCharacter::on_begin() {
    // Move's keys give its value a direction: x right, y ahead.
    input.bind_key("Player", "Move", forward_key, ps2::Vec3(0.0f, 1.0f, 0.0f));
    input.bind_key("Player", "Move", back_key, ps2::Vec3(0.0f, -1.0f, 0.0f));
    input.bind_key("Player", "Move", right_key, ps2::Vec3(1.0f, 0.0f, 0.0f));
    input.bind_key("Player", "Move", left_key, ps2::Vec3(-1.0f, 0.0f, 0.0f));
    input.bind_key("Player", "Run", run_key);
    input.bind_key("Player", "Jump", jump_key);
    input.bind_key("Player", "SwitchView", view_key);
    input.add_context("Player");
    movement.set_max_walk_speed(walk_speed);
    use_view();
}

void PlayerCharacter::on_tick(float) {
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
    if (input.action_started("SwitchView")) {
        third_person = !third_person;
        use_view();
    }
}

void PlayerCharacter::use_view() {
    camera.set_arm_length(third_person ? arm_length : 0.0f);
    movement.set_orient_to_movement(third_person);
}
