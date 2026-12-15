#pragma once
#include <ps2/actor.hpp>

/// The player's controls: looking, walking, running, jumping and the first /
/// third person view. Put it on the Player. Its keys are input actions in the
/// mapping context "Player", bound to the key fields below:
///
/// - "Look" (the mouse's movement, MouseXY): turns the view, `look_sensitivity`
///   radians a pixel, up and down within `pitch_min` and `pitch_max`; with
///   `invert_look`, pushing the mouse away looks down.
/// - "Move" (W, S, D, A): walks the way the view faces, kept level.
/// - "Run" (Shift): walks at `run_speed` while held, else `walk_speed`.
/// - "Jump" (Space): jumps when standing.
/// - "SwitchView" (V): first person, or the view `arm_length` behind the eyes,
///   turning to face the way it walks.
/// - "FreeMouse" (Escape): frees the mouse, to get out of the window; "TakeMouse"
///   (the left button): takes it back. (In the editor's Play, Esc is the
///   editor's Stop and Shift+F1 frees the mouse, as in Unreal.)
///
/// Written from general engine functions (input actions, motion.add_yaw_input,
/// motion.add_pitch_input, camera.set_view_pitch_limits, motion.add_input,
/// motion.control_rotation, movement.set_max_walk_speed, movement.jump,
/// movement.set_orient_to_movement, camera.set_arm_length,
/// input.set_mouse_captured): the engine reads none of these keys, nor the
/// mouse, itself.
class PlayerCharacter : public ps2::Character {
public:
    /// Metres per second, walking and running.
    float walk_speed = 4.0f;
    float run_speed = 8.0f;
    /// How far behind the eyes the third person view is, in metres.
    float arm_length = 4.5f;
    /// Starts in third person.
    bool third_person = false;
    /// Radians the view turns for each pixel the mouse moves.
    float look_sensitivity = 0.0025f;
    /// Pushing the mouse away looks down.
    bool invert_look = false;
    /// How far down and up the view turns, in radians (about 83 degrees).
    float pitch_min = -1.45f;
    float pitch_max = 1.45f;
    /// The keys bound to the actions.
    std::string look_key = "MouseXY";
    std::string forward_key = "W";
    std::string back_key = "S";
    std::string left_key = "A";
    std::string right_key = "D";
    std::string run_key = "Shift";
    std::string jump_key = "Space";
    std::string view_key = "V";
    std::string free_mouse_key = "Escape";
    std::string take_mouse_key = "MouseLeft";

    static void fields(ps2::Fields<PlayerCharacter>& f) {
        f.add("walk_speed", &PlayerCharacter::walk_speed).tooltip("Walking.").units(ps2::Unit::MetresPerSecond).clamp_min(0);
        f.add("run_speed", &PlayerCharacter::run_speed)
            .tooltip("Running, with the action \"Run\" held.")
            .units(ps2::Unit::MetresPerSecond)
            .clamp_min(0);
        f.add("arm_length", &PlayerCharacter::arm_length)
            .tooltip("How far behind the eyes the third person view is.")
            .units(ps2::Unit::Metres)
            .clamp_min(0);
        f.add("third_person", &PlayerCharacter::third_person).tooltip("Starts in third person.");
        f.add("look_sensitivity", &PlayerCharacter::look_sensitivity)
            .tooltip("Radians the view turns for each pixel the mouse moves.")
            .clamp_min(0);
        f.add("invert_look", &PlayerCharacter::invert_look).tooltip("Pushing the mouse away looks down.");
        f.add("pitch_min", &PlayerCharacter::pitch_min).tooltip("How far down the view turns.").units(ps2::Unit::Radians);
        f.add("pitch_max", &PlayerCharacter::pitch_max).tooltip("How far up the view turns.").units(ps2::Unit::Radians);
        f.add("look_key", &PlayerCharacter::look_key).tooltip("The key bound to the action \"Look\".");
        f.add("forward_key", &PlayerCharacter::forward_key).tooltip("The key that moves forward (action \"Move\").");
        f.add("back_key", &PlayerCharacter::back_key).tooltip("The key that moves back (action \"Move\").");
        f.add("left_key", &PlayerCharacter::left_key).tooltip("The key that moves left (action \"Move\").");
        f.add("right_key", &PlayerCharacter::right_key).tooltip("The key that moves right (action \"Move\").");
        f.add("run_key", &PlayerCharacter::run_key).tooltip("The key bound to the action \"Run\".");
        f.add("jump_key", &PlayerCharacter::jump_key).tooltip("The key bound to the action \"Jump\".");
        f.add("view_key", &PlayerCharacter::view_key).tooltip("The key bound to the action \"SwitchView\".");
        f.add("free_mouse_key", &PlayerCharacter::free_mouse_key).tooltip("The key that frees the mouse.");
        f.add("take_mouse_key", &PlayerCharacter::take_mouse_key).tooltip("The key (or button) that takes the mouse back.");
    }

    void on_begin() override;
    void on_tick(float dt) override;

private:
    /// Puts the view and the way the body turns as `third_person` says.
    void use_view();
};
