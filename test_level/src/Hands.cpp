#include "Hands.h"

#include <algorithm>

void Hands::on_begin() {
    // E is an action, "Use", its key the project's (the mapping context
    // "Hands"): what reads it doesn't change when the key does.
    make_widget();
    shown.clear();
    held = nos::Entity();
    pressing = false;
}

void Hands::make_widget() {
    const nos::Colour bone{0.92f, 0.92f, 0.88f};
    nos::Entity root = widgets.create_on_screen();
    nos::Entity crosshair = widgets.add(root, nos::WidgetType::Image, "Crosshair");
    widgets.set_anchor(crosshair, nos::Anchor::Centre);
    widgets.set_size(crosshair, crosshair_size, crosshair_size);
    widgets.set_colour(crosshair, {bone.r, bone.g, bone.b, 0.6f});
    prompt_text = widgets.add(root, nos::WidgetType::Text, "Prompt");
    widgets.set_anchor(prompt_text, nos::Anchor::Centre);
    widgets.set_position(prompt_text, 0.0f, 56.0f);
    widgets.set_font(prompt_text, "", prompt_size);
    widgets.set_colour(prompt_text, bone);
    widgets.set_shadow(prompt_text, 2.0f, 2.0f);
}

void Hands::on_tick(float) {
    if (held && !transform.get_of(held)) held = nos::Entity();  // removed by something else
    if (use_panels()) {
        show_prompt("");
        return;
    }
    std::optional<nos::Hit> hit = look_at();
    std::string prompt = prompt_for(hit);
    show_prompt(prompt);
    if (prompt.empty() || !input.action_started("Use")) {
        return;
    }
    if (held) put_down();
    else if (tags.has(hit->object, "Pickup")) pick_up(hit->object);
    else events.send(hit->object, "use");
}

void Hands::view_line(nos::Vec3& start, nos::Vec3& end) {
    // Along the player's view. In third person the view is behind the player,
    // looking at its head, so the reach counts from where the view's line passes
    // the player (in first person that's the view itself).
    nos::Transform view = camera.view_point();
    nos::Vec3 ahead = view.forward();
    start = view.translation;
    float flat = ahead.x * ahead.x + ahead.z * ahead.z;
    if (auto at = transform.location_of(world.player_pawn()); at && flat > 1e-4f) {
        nos::Vec3 away = *at - view.translation;
        start += ahead * std::max(0.0f, (away.x * ahead.x + away.z * ahead.z) / flat);
    }
    end = start + ahead * reach;
}

std::optional<nos::Hit> Hands::look_at() {
    nos::Vec3 start, end;
    view_line(start, end);
    // The player is left out; a held thing doesn't collide, so the ray goes past it.
    return physics.cast_ray(start, end, {world.player_pawn()});
}

bool Hands::use_panels() {
    // Use let go anywhere lets go of the pointer's button too.
    if (pressing && !input.is_action_down("Use")) {
        widgets.release_pointer();
        pressing = false;
    }
    if (held) return false;  // hands full
    nos::Vec3 start, end;
    view_line(start, end);
    if (!widgets.aim_pointer(start, end, {world.player_pawn()})) return false;
    if (input.action_started("Use")) {
        widgets.press_pointer();
        pressing = true;
    }
    return true;
}

std::string Hands::prompt_for(const std::optional<nos::Hit>& hit) {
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
    // The key shown is the one bound to Use now, so it follows a rebinding.
    std::string text;
    if (!prompt.empty()) {
        std::vector<std::string> keys = input.keys_for_action("Use");
        text = keys.empty() ? prompt : "[" + keys.front() + "] " + prompt;
    }
    if (text == shown) return;
    shown = text;
    widgets.set_text(prompt_text, text);
}

void Hands::pick_up(nos::Entity thing) {
    auto at = transform.get_of(thing);
    nos::Entity view = camera.object();
    if (!at || !view) return;
    held = thing;
    rest_rotation = at->rotation;
    // Its size as it lies, to find room for it when it's put down.
    if (auto bounds = transform.bounds_of(thing)) {
        rest_middle = bounds->center - at->translation;
        rest_half_size = bounds->half_size;
    } else {
        rest_middle = nos::Vec3();
        rest_half_size = nos::Vec3(0.05f, 0.05f, 0.05f);
    }
    // Not colliding while carried: the player doesn't bump into it, rays miss it.
    physics.set_collision_enabled(thing, false);
    // Held below the middle of the view, turned the way it was as seen from there.
    nos::Transform offset = *at;
    offset.translation = nos::Vec3(0.0f, -hold_below, -hold_distance);
    offset.rotation = camera.view_point().rotation.inverse() * at->rotation;
    transform.attach(thing, view, offset);
    sound.play(pick_up_sound);
}

bool Hands::room_on(const nos::Hit& on) {
    // Its bottom just above the surface, then nothing solid where it would be;
    // a little smaller, so it can touch what's next to it.
    nos::Vec3 middle = on.point + nos::Vec3(0.0f, put_down_lift + rest_half_size.y, 0.0f);
    put_down_at = middle - rest_middle;
    return physics.overlap_box(middle, rest_half_size * 0.9f, nos::Quat(), {held}).empty();
}

void Hands::put_down() {
    transform.detach(held);
    if (auto at = transform.get_of(held)) {
        at->translation = put_down_at;
        at->rotation = rest_rotation;
        transform.set_of(held, *at);
    }
    physics.set_collision_enabled(held, true);
    // From where it lands, not from the hands.
    sound.play_with(nos::SoundSource::once(put_down_sound), nos::SoundPlace::at(put_down_at));
    held = nos::Entity();
}
