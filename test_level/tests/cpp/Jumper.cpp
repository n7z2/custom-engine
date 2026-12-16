// A class only for tests/classes.rs, not one of the Apartment's: the character
// functions the Apartment's PlayerCharacter doesn't call itself, from C++. It
// tags itself with what it saw as it begins:
// - "Orients" (a character turns to face the way it walks as it starts), then
//   "FacesLook" once set_orient_to_movement(false) took;
// - "LooksAhead" (its control rotation is its object's turn: -z ahead), "Arm"
//   (the player's view put `arm` metres back reads back so), "PitchLimits"
//   (the player's view pitch limits set read back so).
// Once it has stood for a moment it jumps, and takes the jump back with
// stop_jumping if `cancel`.
#include <nos/actor.hpp>

#include <cmath>

class Jumper : public nos::Character {
public:
    bool cancel = false;
    float arm = 2.5f;

    static void fields(nos::Fields<Jumper>& f) {
        f.add("cancel", &Jumper::cancel);
        f.add("arm", &Jumper::arm);
    }

    void on_begin() override {
        if (movement.orient_to_movement()) tags.add(self, "Orients");
        movement.set_orient_to_movement(false);
        if (!movement.orient_to_movement()) tags.add(self, "FacesLook");
        nos::Vec3 ahead = motion.control_rotation() * nos::Vec3(0.0f, 0.0f, -1.0f);
        if (std::abs(ahead.z + 1.0f) < 1e-4f) tags.add(self, "LooksAhead");
        camera.set_arm_length(arm);
        if (camera.arm_length() == arm) tags.add(self, "Arm");
        camera.set_view_pitch_limits(-0.5f, 0.75f);
        if (camera.view_pitch_min() == -0.5f && camera.view_pitch_max() == 0.75f) tags.add(self, "PitchLimits");
        jumped = false;
        waited = 0.0f;
    }

    void on_tick(float dt) override {
        waited += dt;
        if (jumped || waited < 0.3f) return;
        jumped = true;
        movement.jump();
        if (cancel) movement.stop_jumping();
    }

private:
    bool jumped = false;
    float waited = 0.0f;
};

extern "C" const NosClass* const* jumper_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Jumper)};
    *count = 1;
    return list;
}
