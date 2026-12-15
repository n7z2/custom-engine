#pragma once
#include <ps2/actor.hpp>

/// Sends an event to another object when the player walks into its collision
/// volume: slam a door, wake a monster. Attach it to an Empty and give that a
/// volume in Details (Collision Volume: a Box, OverlapOnlyPawn).
class EventZone : public ps2::Actor {
public:
    static constexpr bool ticks = false;

    /// The object to tell, chosen in Details.
    ps2::Entity target;
    /// And every object with this tag, e.g. "Door" (set in their Details).
    std::string tag;
    /// What to tell it, e.g. "close" for a Door.
    std::string event = "open";
    /// Seconds to wait first.
    float delay = 0.0f;
    /// Only the first time.
    bool once = true;

    static void fields(ps2::Fields<EventZone>& f) {
        f.add("target", &EventZone::target).tooltip("The object to tell.");
        f.add("tag", &EventZone::tag).tooltip("And every object with this tag, e.g. \"Door\" (set in their Details).");
        f.add("event", &EventZone::event).tooltip("What to tell it, e.g. \"close\" for a Door.");
        f.add("delay", &EventZone::delay).tooltip("How long to wait first.").units(ps2::Unit::Seconds).clamp_min(0);
        f.add("once", &EventZone::once).tooltip("Only the first time the player walks in.");
    }

    void on_overlap_begin(ps2::Entity other) override;

private:
    /// Tells the target and the tagged objects, `delay` seconds after the player
    /// walked in.
    void fire();

    bool done = false;
};
