#include "Hands.h"

void Hands::on_begin() {
    hud = widgets.show(widget);
    shown.clear();
    held = ps2::Entity();
}

void Hands::on_tick(float) {
    if (held && !transform.get_of(held)) held = ps2::Entity();  // removed by something else
    // A held thing doesn't collide, so the ray goes past it.
    std::optional<ps2::Hit> hit = look_ray(reach);
    std::string prompt = prompt_for(hit);
    show_prompt(prompt);
    if (prompt.empty() || !input.just_pressed("E")) {
        return;
    }
    if (held) put_down();
    else if (tags.has(hit->object, "Pickup")) pick_up(hit->object);
    else events.send(hit->object, "use");
}

std::string Hands::prompt_for(const std::optional<ps2::Hit>& hit) {
    if (!hit) return "";
    if (held) {
        // Only on something facing up (a table, the floor) with room for it.
        return hit->normal.y > 0.7f && room_on(*hit) ? "Put down" : "";
    }
    if (tags.has(hit->object, "Pickup")) return "Pick up";
    if (tags.has(hit->object, "Door")) return tags.has(hit->object, "Open") ? "Close" : "Open";
    if (tags.has(hit->object, "Usable")) return "Use";
    return "";
}

void Hands::show_prompt(const std::string& prompt) {
    if (prompt == shown) return;
    shown = prompt;
    widgets.set_text(hud, "Prompt", prompt.empty() ? "" : "[E] " + prompt);
}

void Hands::pick_up(ps2::Entity thing) {
    auto at = transform.get_of(thing);
    ps2::Entity view = camera.object();
    if (!at || !view) return;
    held = thing;
    rest_rotation = at->rotation;
    // Its size as it lies, to find room for it when it's put down.
    if (auto bounds = transform.bounds_of(thing)) {
        rest_middle = bounds->center - at->translation;
        rest_half_size = bounds->half_size;
    } else {
        rest_middle = ps2::Vec3();
        rest_half_size = ps2::Vec3(0.05f, 0.05f, 0.05f);
    }
    // Not colliding while carried: the player doesn't bump into it, rays miss it.
    physics.set_collision_enabled(thing, false);
    // Held below the middle of the view, turned the way it was as seen from there.
    ps2::Transform offset = *at;
    offset.translation = ps2::Vec3(0.0f, -hold_below, -hold_distance);
    offset.rotation = camera.view_point().rotation.inverse() * at->rotation;
    transform.attach(thing, view, offset);
    sound.play(pick_up_sound);
}

bool Hands::room_on(const ps2::Hit& on) {
    // Its bottom just above the surface, then nothing solid where it would be;
    // a little smaller, so it can touch what's next to it.
    ps2::Vec3 middle = on.point + ps2::Vec3(0.0f, put_down_lift + rest_half_size.y, 0.0f);
    put_down_at = middle - rest_middle;
    return physics.overlap_box(middle, rest_half_size * 0.9f, ps2::Quat(), {held}).empty();
}

void Hands::put_down() {
    transform.detach(held);
    if (auto at = transform.get_of(held)) {
        at->translation = put_down_at;
        at->rotation = rest_rotation;
        transform.set_of(held, *at);
    }
    physics.set_collision_enabled(held, true);
    sound.play(put_down_sound);
    held = ps2::Entity();
}
