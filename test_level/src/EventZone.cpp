#include "EventZone.h"

#include <cmath>

void EventZone::tick(ps2::Context& ctx) {
    auto player = ctx.position_of(ctx.player());
    if (!player) {
        return;
    }
    ps2::Transform zone = ctx.transform();
    ps2::Vec3 offset = zone.rotation.inverse() * (*player - zone.translation);
    bool inside = std::abs(offset.x) < width / 2 && std::abs(offset.y) < height / 2 &&
                  std::abs(offset.z) < depth / 2;

    bool entered = inside && !was_inside;
    was_inside = inside;
    if (entered && !(once && done)) {
        done = true;
        ctx.after(delay, "fire");
    }
}

void EventZone::on_event(ps2::Context& ctx, const std::string& name, ps2::Entity) {
    if (name != "fire") {
        return;
    }
    if (!target.empty()) {
        if (ps2::Entity found = ctx.find(target)) {
            ctx.send(found, event);
        } else {
            ctx.warn("there is no object named \"" + target + "\"");
        }
    }
    if (!tag.empty()) {
        std::vector<ps2::Entity> tagged = ctx.find_all_tagged(tag);
        for (ps2::Entity found : tagged) {
            ctx.send(found, event);
        }
        if (tagged.empty()) {
            ctx.warn("there is no object tagged \"" + tag + "\"");
        }
    }
}
