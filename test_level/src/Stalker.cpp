#include "Stalker.h"

void Stalker::on_begin() {
    movement.set_max_walk_speed(speed);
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
    // Seen: drawn lately (in the player's view, or a watched security camera),
    // and nothing solid between it and the player.
    bool seen = rendering.was_drawn(0.2f) && sight.has_line_to(player);
    if (asleep || distance > notice_distance || seen) {
        nav.stop(); // on_move_done(Stopped) clears `chasing`
        return;
    }
    // Once on its way it follows the player by itself, until the move ends.
    if (!chasing) {
        chasing = nav.move_to_object(player, 0.5f) == ps2::MoveResult::Done;
    }
    if (distance < 1.0f) {
        if (auto at = transform.get_of(player)) {
            at->translation = *player_start;
            transform.set_of(player, *at);
        }
    }
}

void Stalker::on_move_done(ps2::MoveEnd) {
    // Arrived, blocked or stopped: the next on_tick decides again.
    chasing = false;
}
