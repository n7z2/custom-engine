#include "EventZone.h"

void EventZone::on_overlap_begin(nos::Entity other) {
    if (other != world.player_pawn() || (once && done)) {
        return;
    }
    done = true;
    // Waits, then tells: a routine of its own, gone if the zone is removed.
    routines.start(nos::Routine().wait(delay).then([this] { fire(); }));
}

void EventZone::fire() {
    // A target the level doesn't have is none (the engine warns as play starts).
    if (target) {
        events.send(target, event);
    }
    if (!tag.empty()) {
        std::vector<nos::Entity> tagged = world.all_with_tag(tag);
        for (nos::Entity found : tagged) {
            events.send(found, event);
        }
        if (tagged.empty()) {
            log.warning("there is no object tagged \"" + tag + "\"");
        }
    }
    if (!prefab.empty()) {
        std::optional<nos::Transform> at = transform.get_of(prefab_at ? prefab_at : self);
        if (at) {
            at->scale = nos::Vec3::one();
            if (!prefab_at) {
                // The zone's place is the middle of its volume: down to the floor under it.
                nos::Vec3 below = at->translation - nos::Vec3::unit_y() * 20.0f;
                if (std::optional<nos::Hit> floor = physics.cast_ray(at->translation, below, {world.player_pawn()})) {
                    at->translation = floor->point;
                }
            }
            world.spawn_prefab(prefab, *at);
        }
    }
    if (push) {
        throw_at_player();
    }
}

void EventZone::throw_at_player() {
    std::optional<nos::Vec3> from = transform.location_of(push);
    std::optional<nos::Vec3> to = transform.location_of(world.player_pawn());
    if (!from || !to) {
        return;
    }
    nos::Vec3 toward = *to - *from;
    toward.y = 0.0f;
    // A little up, so it leaves what it stands on rather than scraping it.
    nos::Vec3 throw_velocity = (toward.normalized() + nos::Vec3::unit_y() * 0.3f) * push_speed;
    // A change of speed, so a heavy crate flies as far as a light one; warns
    // by itself if `push` doesn't simulate physics.
    physics.add_impulse(push, throw_velocity, true);
}
