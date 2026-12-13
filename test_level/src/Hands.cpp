#include "Hands.h"

void Hands::begin_play(ps2::Context& ctx) {
    hud = ctx.show_widget(widget);
    shown.clear();
    held = ps2::Entity();
}

void Hands::tick(ps2::Context& ctx) {
    if (held && !ctx.transform_of(held)) held = ps2::Entity();  // destroyed by something else
    // A held thing isn't solid, so the ray goes past it.
    std::optional<ps2::Hit> hit = ctx.look_ray(reach);
    std::string prompt = prompt_for(ctx, hit);
    show_prompt(ctx, prompt);
    if (prompt.empty() || !ctx.key_just_pressed("E")) {
        return;
    }
    if (held) put_down(ctx);
    else if (ctx.has_tag(hit->object, "Pickup")) pick_up(ctx, hit->object);
    else ctx.send(hit->object, "use");
}

std::string Hands::prompt_for(ps2::Context& ctx, const std::optional<ps2::Hit>& hit) {
    if (!hit) return "";
    if (held) {
        // Only on something facing up (a table, the floor) with room for it.
        return hit->normal.y > 0.7f && room_on(ctx, *hit) ? "Put down" : "";
    }
    if (ctx.has_tag(hit->object, "Pickup")) return "Pick up";
    if (ctx.has_tag(hit->object, "Door")) return ctx.has_tag(hit->object, "Open") ? "Close" : "Open";
    if (ctx.has_tag(hit->object, "Usable")) return "Use";
    return "";
}

void Hands::show_prompt(ps2::Context& ctx, const std::string& prompt) {
    if (prompt == shown) return;
    shown = prompt;
    ctx.set_text(hud, "Prompt", prompt.empty() ? "" : "[E] " + prompt);
}

void Hands::pick_up(ps2::Context& ctx, ps2::Entity thing) {
    auto at = ctx.transform_of(thing);
    ps2::Entity view = ctx.view();
    if (!at || !view) return;
    held = thing;
    rest_rotation = at->rotation;
    // Its size as it lies, to find room for it when it's put down.
    if (auto bounds = ctx.bounds_of(thing)) {
        rest_middle = bounds->center - at->translation;
        rest_half_size = bounds->half_size;
    } else {
        rest_middle = ps2::Vec3();
        rest_half_size = ps2::Vec3(0.05f, 0.05f, 0.05f);
    }
    // Not solid while carried: the player doesn't bump into it, rays miss it.
    ctx.set_solid(thing, false);
    // Held below the middle of the view, turned the way it was as seen from there.
    ps2::Transform offset = *at;
    offset.translation = ps2::Vec3(0.0f, -hold_below, -hold_distance);
    offset.rotation = ctx.view_transform().rotation.inverse() * at->rotation;
    ctx.attach(thing, view, offset);
    ctx.play_sound(pick_up_sound);
}

bool Hands::room_on(ps2::Context& ctx, const ps2::Hit& on) {
    // Its bottom just above the surface, then nothing solid where it would be;
    // a little smaller, so it can touch what's next to it.
    ps2::Vec3 middle = on.point + ps2::Vec3(0.0f, put_down_lift + rest_half_size.y, 0.0f);
    put_down_at = middle - rest_middle;
    return ctx.overlap_box(middle, rest_half_size * 0.9f, ps2::Quat(), {held}).empty();
}

void Hands::put_down(ps2::Context& ctx) {
    ctx.detach(held);
    if (auto at = ctx.transform_of(held)) {
        at->translation = put_down_at;
        at->rotation = rest_rotation;
        ctx.set_transform_of(held, *at);
    }
    ctx.set_solid(held, true);
    ctx.play_sound(put_down_sound);
    held = ps2::Entity();
}
