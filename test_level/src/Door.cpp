#include "Door.h"

#include <algorithm>

void Door::begin_play(ps2::Context& ctx) {
    closed = ctx.transform();
}

void Door::interact(ps2::Context& ctx, ps2::Entity by) {
    if (locked) {
        ctx.play_sound(locked_sound);
        return;
    }
    open = !open;
    // Open away from whoever uses it.
    if (auto user = ctx.position_of(by); open && user) {
        ps2::Vec3 offset = closed.rotation.inverse() * (*user - closed.translation);
        backwards = offset.z > 0.0f;
    }
}

std::optional<std::string> Door::prompt() const {
    return open ? "Close" : "Open";
}

void Door::on_event(ps2::Context&, const std::string& event, ps2::Entity) {
    if (event == "open") open = true;
    else if (event == "close") open = false;
    else if (event == "lock") locked = true;
    else if (event == "unlock") locked = false;
}

void Door::tick(ps2::Context& ctx) {
    float target = !open ? 0.0f : backwards ? -angle : angle;
    if (current == target) {
        return;
    }
    if (current == 0.0f) {
        ctx.play_sound(open_sound);
    }
    float step = speed * ctx.dt();
    current += std::clamp(target - current, -step, step);

    if (current == 0.0f) {
        ctx.play_sound(close_sound);
    }

    // Turn around the hinge instead of the middle.
    ps2::Vec3 hinge_at = ps2::Vec3::unit_x() * hinge;
    ps2::Quat swing = ps2::Quat::from_rotation_y(ps2::radians(current));
    ps2::Transform transform = closed;
    transform.rotation = closed.rotation * swing;
    transform.translation += closed.rotation * (hinge_at - swing * hinge_at);
    ctx.set_transform(transform);
}
