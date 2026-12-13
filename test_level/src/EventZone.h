#pragma once
#include <ps2/actor.hpp>

/// Sends an event to another object when the player walks in: slam a door,
/// wake a monster. Attach it to an Empty; its position is the zone's middle.
class EventZone : public ps2::Actor {
public:
    /// Size in metres.
    float width = 2.0f;
    float height = 3.0f;
    float depth = 2.0f;
    /// Name of the object to tell, as in the Outliner.
    std::string target;
    /// And every object with this tag, e.g. "Door" (set in their Details).
    std::string tag;
    /// What to tell it, e.g. "close" for a Door.
    std::string event = "open";
    /// Seconds to wait first.
    float delay = 0.0f;
    /// Only the first time.
    bool once = true;

    static void fields(ps2::Fields<EventZone>& f) {
        f.add("width", &EventZone::width);
        f.add("height", &EventZone::height);
        f.add("depth", &EventZone::depth);
        f.add("target", &EventZone::target);
        f.add("tag", &EventZone::tag);
        f.add("event", &EventZone::event);
        f.add("delay", &EventZone::delay);
        f.add("once", &EventZone::once);
    }

    void on_tick(float dt) override;

private:
    /// Tells the target and the tagged objects, `delay` seconds after the player
    /// walked in.
    void fire();

    bool was_inside = false;
    bool done = false;
};
