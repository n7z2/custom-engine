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
}
