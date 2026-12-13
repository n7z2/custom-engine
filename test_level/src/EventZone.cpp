#include "EventZone.h"

#include <cmath>

void EventZone::on_tick(float) {
    auto player = transform.location_of(world.player_pawn());
    if (!player) {
        return;
    }
    ps2::Transform zone = transform.get();
    ps2::Vec3 offset = zone.rotation.inverse() * (*player - zone.translation);
    bool inside = std::abs(offset.x) < width / 2 && std::abs(offset.y) < height / 2 &&
                  std::abs(offset.z) < depth / 2;

    bool entered = inside && !was_inside;
    was_inside = inside;
    if (entered && !(once && done)) {
        done = true;
        timers.after(delay, [this] { fire(); });
    }
}

void EventZone::fire() {
    if (!target.empty()) {
        if (ps2::Entity found = world.find(target)) {
            events.send(found, event);
        } else {
            log.warning("there is no object named \"" + target + "\"");
        }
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
}
