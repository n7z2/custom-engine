#pragma once
#include <ps2/actor.hpp>

/// The player's flashlight: a beam held low and to the right of the eyes that
/// follows where the player looks, turning after the view a little as if
/// carried, switched on and off with F. Put it on an object of its own (the
/// Apartment's "Flashlight", an Empty next to the Player): its object becomes
/// the light and is attached to the root of the player's view arm (the eyes),
/// so it shines from the player in third person too.
///
/// F is the action "Flashlight", bound to `key` in the mapping context
/// "Flashlight" (input.bind_key, add_context).
///
/// Written from general engine functions (input actions, light.add_spot_light,
/// light.set_intensity / set_colour / set_range / set_cone_angle / set_visible,
/// camera.arm_object, transform.attach, transform.set_attach_lag):
/// the engine has no flashlight and reads no F itself.
class Flashlight : public ps2::Actor {
public:
    /// The key bound to the action "Flashlight".
    std::string key = "F";
    /// On as play starts.
    bool starts_on = false;
    /// The beam: how bright, its colour (0 to 1, as a colour picker), how far
    /// it reaches in metres, and degrees from its middle to its edge.
    float intensity = 1.8f;
    float red = 1.0f;
    float green = 0.95f;
    float blue = 0.82f;
    float range = 14.0f;
    float cone_angle = 24.0f;
    /// How quickly the beam turns after the view (0: at once). Lower feels heavier.
    float follow_speed = 14.0f;
    /// Where it's held from the eyes, in metres: right, and below.
    float hand_right = 0.2f;
    float hand_below = 0.25f;

    static void fields(ps2::Fields<Flashlight>& f) {
        f.add("key", &Flashlight::key).tooltip("The key bound to the action \"Flashlight\".");
        f.add("starts_on", &Flashlight::starts_on).tooltip("On as play starts.");
        f.add("intensity", &Flashlight::intensity).tooltip("How bright the beam is.").clamp_min(0);
        f.add("red", &Flashlight::red).tooltip("The beam's colour, 0 to 1, as a colour picker.").clamp_min(0).clamp_max(1);
        f.add("green", &Flashlight::green).tooltip("The beam's colour, 0 to 1, as a colour picker.").clamp_min(0).clamp_max(1);
        f.add("blue", &Flashlight::blue).tooltip("The beam's colour, 0 to 1, as a colour picker.").clamp_min(0).clamp_max(1);
        f.add("range", &Flashlight::range).tooltip("How far the beam reaches.").units(ps2::Unit::Metres).clamp_min(0);
        f.add("cone_angle", &Flashlight::cone_angle)
            .tooltip("From the beam's middle to its edge.")
            .units(ps2::Unit::Degrees)
            .clamp_min(1)
            .clamp_max(89);
        f.add("follow_speed", &Flashlight::follow_speed)
            .tooltip("How quickly the beam turns after the view (0: at once). Lower feels heavier.")
            .clamp_min(0);
        f.add("hand_right", &Flashlight::hand_right).tooltip("How far right of the eyes it's held.").units(ps2::Unit::Metres);
        f.add("hand_below", &Flashlight::hand_below).tooltip("How far below the eyes it's held.").units(ps2::Unit::Metres);
    }

    void on_begin() override;
    void on_tick(float dt) override;

private:
    bool on = false;
    /// The root of the view's arm it's attached to.
    ps2::Entity arm;

    /// Attaches it to the root of the player's view arm, at the eyes.
    void hold();
};
