#include "Hands.h"

void Hands::begin_play(ps2::Context& ctx) {
    hud = ctx.show_widget(widget);
    shown.clear();
    held = ps2::Entity();
}

void Hands::tick(ps2::Context& ctx) {
    if (held) hold(ctx);
    // A held thing isn't solid, so the ray goes past it.
    std::optional<ps2::Hit> hit = ctx.look_ray(reach);
    std::string prompt = prompt_for(ctx, hit);
    show_prompt(ctx, prompt);
    if (prompt.empty() || !ctx.key_just_pressed("E")) {
        return;
    }
    if (held) put_down(ctx, *hit);
    else if (ctx.has_tag(hit->object, "Pickup")) pick_up(ctx, hit->object);
    else ctx.send(hit->object, "use");
}

std::string Hands::prompt_for(ps2::Context& ctx, const std::optional<ps2::Hit>& hit) {
    if (!hit) return "";
    if (held) {
        // Only on something facing up: a table, the floor.
        return hit->normal.y > 0.7f ? "Put down" : "";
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
    if (!at) return;
    held = thing;
    rest_rotation = at->rotation;
    held_turn = ctx.view_transform().rotation.inverse() * at->rotation;
    // Not solid while carried: the player doesn't bump into it, rays miss it.
    ctx.set_solid(thing, false);
    ctx.play_sound(pick_up_sound);
    hold(ctx);
}

void Hands::hold(ps2::Context& ctx) {
    auto at = ctx.transform_of(held);
    if (!at) {
        held = ps2::Entity();  // destroyed by something else
        return;
    }
    ps2::Transform view = ctx.view_transform();
    at->translation = view.translation + view.rotation * ps2::Vec3(0.0f, -hold_below, -hold_distance);
    at->rotation = view.rotation * held_turn;
    ctx.set_transform_of(held, *at);
}

void Hands::put_down(ps2::Context& ctx, const ps2::Hit& on) {
    if (auto at = ctx.transform_of(held)) {
        at->translation = on.point + on.normal * put_down_lift;
        at->rotation = rest_rotation;
        ctx.set_transform_of(held, *at);
    }
    ctx.set_solid(held, true);
    ctx.play_sound(put_down_sound);
    held = ps2::Entity();
}
