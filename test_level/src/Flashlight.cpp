#include "Flashlight.h"

void Flashlight::on_begin() {
    input.bind_key("Flashlight", "Flashlight", key);
    input.add_context("Flashlight");
    light.add_spot_light(self);
    light.set_intensity(self, intensity);
    light.set_colour(self, ps2::Colour(red, green, blue));
    light.set_range(self, range);
    light.set_cone_angle(self, cone_angle);
    on = starts_on;
    light.set_visible(self, on);
    hold();
}

void Flashlight::on_tick(float) {
    if (input.action_started("Flashlight")) {
        on = !on;
        light.set_visible(self, on);
    }
    // There was no player yet as it began.
    if (!arm) hold();
}

void Flashlight::hold() {
    // The root of the view's arm: at the eyes and turned where the player
    // looks, in first and third person alike.
    arm = camera.arm_object();
    if (!arm) return;
    ps2::Transform offset;
    offset.translation = ps2::Vec3(hand_right, -hand_below, 0.0f);
    transform.attach(self, arm, offset);
    // It keeps up with the eyes at once, but turns after the view.
    transform.set_attach_lag(self, 0.0f, follow_speed);
}
