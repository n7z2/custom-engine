#include "EventZone.h"

void EventZone::on_overlap_begin(ps2::Entity other) {
    if (other != world.player_pawn() || (once && done)) {
        return;
    }
    done = true;
    timers.after(delay, [this] { fire(); });
}

void EventZone::fire() {
    // A target the level doesn't have is none (the engine warns as play starts).
    if (target) {
        events.send(target, event);
    }
    if (!tag.empty()) {
        std::vector<ps2::Entity> tagged = world.all_with_tag(tag);
        for (ps2::Entity found : tagged) {
            events.send(found, event);
        }
        if (tagged.empty()) {
            log.warning("there is no object tagged \"" + tag + "\"");
        }
    }
    if (!prefab.empty()) {
        std::optional<ps2::Transform> at = transform.get_of(prefab_at ? prefab_at : self);
        if (at) {
            at->scale = ps2::Vec3::one();
            if (!prefab_at) {
                // The zone's place is the middle of its volume: down to the floor under it.
                ps2::Vec3 below = at->translation - ps2::Vec3::unit_y() * 20.0f;
                if (std::optional<ps2::Hit> floor = physics.cast_ray(at->translation, below, {world.player_pawn()})) {
                    at->translation = floor->point;
                }
            }
            world.spawn_prefab(prefab, *at);
        }
    }
}
