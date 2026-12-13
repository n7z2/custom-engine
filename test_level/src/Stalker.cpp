#include "Stalker.h"

void Stalker::on_begin() {
    set_walk_speed_of(self, speed);
}

void Stalker::on_event(const std::string& name, ps2::Entity) {
    if (name == "wake") asleep = false;
    else if (name == "sleep") asleep = true;
}

void Stalker::on_tick(float) {
    ps2::Entity player = world.player_pawn();
    auto target = transform.location_of(player);
    if (!target) {
        return;
    }
    if (!player_start) {
        player_start = *target;
    }

    float distance = transform.distance_to(player);
    if (asleep || distance > notice_distance || seen_by_player()) {
        walk(ps2::Vec3::zero());
        return;
    }
    walk_to(*target, 0.5f);
    if (distance < 1.0f) {
        if (auto at = transform.get_of(player)) {
            at->translation = *player_start;
            transform.set_of(player, *at);
        }
    }
}
