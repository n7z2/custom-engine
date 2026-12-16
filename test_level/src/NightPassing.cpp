#include "NightPassing.h"

#include <algorithm>
#include <cmath>

namespace {
constexpr float SECONDS_IN_HOUR = 3600.0f;
constexpr float HOURS_IN_DAY = 24.0f;
constexpr float DEGREES = 3.14159265f / 180.0f;
}  // namespace

void NightPassing::on_begin() {
    std::optional<float> now = sky.time_of_day();
    if (!now) {
        log.warning("there is no Sky with a Time of day, so no time goes by");
        return;
    }
    start = *now;
    // Past midnight too: from 23 until 4 is 5 hours.
    length = std::fmod(until - start + HOURS_IN_DAY, HOURS_IN_DAY);
    if (length == 0.0f && until != start) {
        length = HOURS_IN_DAY;  // from midnight to 24
    }
    placed = transform.get_of(light_source);
    brightness = light.intensity(light_source);
}

void NightPassing::on_tick(float dt) {
    if (passed >= length || minutes_per_minute <= 0.0f) {
        return;
    }
    passed = std::min(passed + dt * minutes_per_minute / SECONDS_IN_HOUR, length);
    sky.set_time_of_day(start + passed);
    move_light();
}

void NightPassing::move_light() {
    if (!placed) {
        return;
    }
    light.set_intensity(light_source, brightness * (1.0f + (light_at_end - 1.0f) * passed / length));
    if (std::optional<nos::Vec3> middle = transform.location_of(window)) {
        nos::Quat turn = nos::Quat::from_rotation_y(-turn_per_hour * passed * DEGREES);
        nos::Transform now = *placed;
        now.translation = *middle + turn * (placed->translation - *middle);
        now.rotation = turn * placed->rotation;
        transform.set_of(light_source, now);
    }
}
