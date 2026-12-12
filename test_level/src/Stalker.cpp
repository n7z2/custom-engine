#include "Stalker.h"

void Stalker::begin_play(ps2::Context& ctx) {
    ctx.set_walk_speed_of(ctx.entity(), speed);
}

void Stalker::on_event(ps2::Context&, const std::string& event, ps2::Entity) {
    if (event == "wake") asleep = false;
    else if (event == "sleep") asleep = true;
}

void Stalker::tick(ps2::Context& ctx) {
    ps2::Entity player = ctx.player();
    auto target = ctx.position_of(player);
    if (!target) {
        return;
    }
    if (!player_start) {
        player_start = *target;
    }

    float distance = ctx.distance_to(player);
    if (asleep || distance > notice_distance || ctx.seen_by_player()) {
        ctx.walk(ps2::Vec3::zero());
        return;
    }
    ctx.walk_to(*target, 0.5f);
    if (distance < 1.0f) {
        if (auto transform = ctx.transform_of(player)) {
            transform->translation = *player_start;
            ctx.set_transform_of(player, *transform);
        }
    }
}
