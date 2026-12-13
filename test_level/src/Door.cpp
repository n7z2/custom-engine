#include "Door.h"

#include <algorithm>

void Door::begin_play(ps2::Context& ctx) {
    closed = ctx.transform();
    sweep_half_size = ps2::Vec3();
    auto bounds = ctx.bounds_of(ctx.entity());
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
    ps2::Transform transform = closed;
    transform.rotation = closed.rotation * swing;
    transform.translation += closed.rotation * (hinge_at - swing * hinge_at);
    return transform;
}

bool Door::in_the_way(ps2::Context& ctx, const ps2::Transform& at) {
    if (sweep_half_size.x <= 0.0f) return false;
    ps2::Vec3 middle = at.translation + at.rotation * sweep_middle;
    return !ctx.overlap_box(middle, sweep_half_size, at.rotation).empty();
}

void Door::use(ps2::Context& ctx, ps2::Entity by) {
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

void Door::on_event(ps2::Context& ctx, const std::string& event, ps2::Entity from) {
    if (event == "use") use(ctx, from);
    else if (event == "open") open = true;
    else if (event == "close") open = false;
    else if (event == "lock") locked = true;
    else if (event == "unlock") locked = false;
}

void Door::tick(ps2::Context& ctx) {
    // So others can tell from its tags: Hands shows "Close" instead of "Open".
    if (open != tagged_open) {
        tagged_open = open;
        if (open) ctx.add_tag(ctx.entity(), "Open");
        else ctx.remove_tag(ctx.entity(), "Open");
    }
    float target = !open ? 0.0f : backwards ? -angle : angle;
    if (current == target) {
        return;
    }
    float step = speed * ctx.dt();
    float next = current + std::clamp(target - current, -step, step);
    ps2::Transform transform = at_angle(next);
    if (in_the_way(ctx, transform)) {
        return;  // waits until they move
    }
    if (current == 0.0f) {
        ctx.play_sound(open_sound);
    }
    current = next;
    if (current == 0.0f) {
        ctx.play_sound(close_sound);
    }
    ctx.set_transform(transform);
}
