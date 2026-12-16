#pragma once
#include <ps2/actor.hpp>

/// Sends an event to another object when the player walks into its collision
/// volume: slam a door, wake a monster. Attach it to an Empty and give that a
/// volume in Properties (Collision Volume: a Box, Triggered By: Only Characters).
class EventZone : public ps2::Actor {
public:
    static constexpr bool ticks = false;

    /// The object to tell.
    ps2::Entity target;
    /// And every object with this tag, e.g. "Door" (set in their Details).
    std::string tag;
    /// What to tell it, e.g. "close" for a Door.
    std::string event = "open";
    /// How long to wait first.
    float delay = 0.0f;
    /// Only the first time the player walks in.
    bool once = true;

    static void fields(ps2::Fields<EventZone>& f) {
        f.add("target", &EventZone::target);
        f.add("tag", &EventZone::tag);
        f.add("event", &EventZone::event);
        f.add("delay", &EventZone::delay).units(ps2::Unit::Seconds).clamp_min(0);
        f.add("once", &EventZone::once);
    }

    void on_overlap_begin(ps2::Entity other) override;

private:
    /// Tells the target and the tagged objects, `delay` seconds after the player
    /// walked in.
    void fire();

    bool done = false;
};
