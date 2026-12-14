#pragma once
#include <ps2/actor.hpp>

/// The player's controls: walking, running, jumping and the first / third person
/// view. Put it on the Player. Its keys are input actions in the mapping context
/// "Player", bound to the key fields below:
///
/// - "Move" (W, S, D, A): walks the way the view faces, kept level.
/// - "Run" (Shift): walks at `run_speed` while held, else `walk_speed`.
/// - "Jump" (Space): jumps when standing.
/// - "SwitchView" (V): first person, or the view `arm_length` behind the eyes,
///   turning to face the way it walks.
///
/// Written from general engine functions (input actions, motion.add_input,
/// motion.control_rotation, movement.set_max_walk_speed, movement.jump,
/// movement.set_orient_to_movement, camera.set_arm_length): the engine reads
/// none of these keys itself. The mouse still turns the view in the engine.
class PlayerCharacter : public ps2::Character {
public:
    /// Metres per second, walking and running.
    float walk_speed = 4.0f;
    float run_speed = 8.0f;
    /// How far behind the eyes the third person view is, in metres.
    float arm_length = 4.5f;
    /// Starts in third person.
    bool third_person = false;
    /// The keys bound to the actions.
    std::string forward_key = "W";
    std::string back_key = "S";
    std::string left_key = "A";
    std::string right_key = "D";
    std::string run_key = "Shift";
    std::string jump_key = "Space";
    std::string view_key = "V";

    static void fields(ps2::Fields<PlayerCharacter>& f) {
        f.add("walk_speed", &PlayerCharacter::walk_speed);
        f.add("run_speed", &PlayerCharacter::run_speed);
        f.add("arm_length", &PlayerCharacter::arm_length);
        f.add("third_person", &PlayerCharacter::third_person);
        f.add("forward_key", &PlayerCharacter::forward_key);
        f.add("back_key", &PlayerCharacter::back_key);
        f.add("left_key", &PlayerCharacter::left_key);
        f.add("right_key", &PlayerCharacter::right_key);
        f.add("run_key", &PlayerCharacter::run_key);
        f.add("jump_key", &PlayerCharacter::jump_key);
        f.add("view_key", &PlayerCharacter::view_key);
    }

    void on_begin() override;
    void on_tick(float dt) override;

private:
    /// Puts the view and the way the body turns as `third_person` says.
    void use_view();
};
