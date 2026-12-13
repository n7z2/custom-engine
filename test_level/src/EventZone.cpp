#include "EventZone.h"

void EventZone::on_overlap_begin(ps2::Entity other) {
    if (other != world.player_pawn() || (once && done)) {
        return;
    }
    done = true;
    timers.after(delay, [this] { fire(); });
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
