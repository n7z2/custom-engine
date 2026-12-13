#include "Door.h"

#include <algorithm>

void Door::on_begin() {
    closed = transform.get();
    sweep_half_size = ps2::Vec3();
    auto bounds = transform.bounds_of(self);
    if (!bounds) return;
    // Its size in its own directions (doors are set square to the world).
    ps2::Vec3 middle = closed.rotation.inverse() * (bounds->center - closed.translation);
    ps2::Vec3 half = closed.rotation.inverse() * bounds->half_size;
    half = ps2::Vec3(std::abs(half.x), std::abs(half.y), std::abs(half.z));
    // From 30% to 95% of the way from the hinge, not at the top or bottom: what
    // it would hit as it swings. Half as thick as it is, so someone only
    // touching it (leaning on it, standing where it shuts) isn't in the way.
    float away = hinge >= 0.0f ? -1.0f : 1.0f;
    float width = half.x * 2.0f;
    sweep_middle = ps2::Vec3(middle.x + away * width * 0.125f, middle.y, middle.z);
    sweep_half_size = ps2::Vec3(width * 0.325f, half.y * 0.85f, half.z * 0.5f);
}

ps2::Transform Door::at_angle(float degrees) const {
    // Turn around the hinge instead of the middle.
    ps2::Vec3 hinge_at = ps2::Vec3::unit_x() * hinge;
    ps2::Quat swing = ps2::Quat::from_rotation_y(ps2::radians(degrees));
    ps2::Transform at = closed;
    at.rotation = closed.rotation * swing;
    at.translation += closed.rotation * (hinge_at - swing * hinge_at);
    return at;
}

bool Door::in_the_way(const ps2::Transform& at) {
    if (sweep_half_size.x <= 0.0f) return false;
    ps2::Vec3 middle = at.translation + at.rotation * sweep_middle;
    return !physics.overlap_box(middle, sweep_half_size, at.rotation).empty();
}

void Door::use(ps2::Entity by) {
    if (locked) {
        sound.play(locked_sound);
        return;
    }
    open = !open;
    // Open away from whoever uses it.
    if (auto user = transform.location_of(by); open && user) {
        ps2::Vec3 offset = closed.rotation.inverse() * (*user - closed.translation);
        backwards = offset.z > 0.0f;
    }
}

void Door::on_event(const std::string& name, ps2::Entity from) {
    if (name == "use") use(from);
    else if (name == "open") open = true;
    else if (name == "close") open = false;
    else if (name == "lock") locked = true;
    else if (name == "unlock") locked = false;
}

void Door::on_tick(float dt) {
    // So others can tell from its tags: Hands shows "Close" instead of "Open".
    if (open != tagged_open) {
        tagged_open = open;
        if (open) tags.add(self, "Open");
        else tags.remove(self, "Open");
    }
    float target = !open ? 0.0f : backwards ? -angle : angle;
    if (current == target) {
        return;
    }
    float step = speed * dt;
    float next = current + std::clamp(target - current, -step, step);
    ps2::Transform at = at_angle(next);
    if (in_the_way(at)) {
        return;  // waits until they move
    }
    if (current == 0.0f) {
        sound.play(open_sound);
    }
    current = next;
    if (current == 0.0f) {
        sound.play(close_sound);
    }
    transform.set(at);
}
