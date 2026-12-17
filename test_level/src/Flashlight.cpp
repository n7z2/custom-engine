#include "Flashlight.h"

void Flashlight::on_begin() {
    light.add_spot_light(self);
    light.set_intensity(self, intensity);
    light.set_colour(self, nos::Colour(red, green, blue));
    light.set_range(self, range);
    light.set_cone_angle(self, cone_angle);
    light.set_fades_evenly(self, fades_evenly);
    light.set_fog_glow(self, fog_glow);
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
    nos::Transform offset;
    offset.translation = nos::Vec3(hand_right, -hand_below, 0.0f);
    transform.attach(self, arm, offset);
    // It keeps up with the eyes at once, but turns after the view.
    transform.set_attach_lag(self, 0.0f, follow_speed);
}
