#pragma once
#include <nos/actor.hpp>

/// Sends an event to another object when the player walks into its collision
/// volume: slam a door, wake a monster; adds a prefab: a thing that falls,
/// a figure standing at the end of the hall; or throws a thing that simulates
/// physics at the player: a crate falling off its stack. Attach it to an Empty and give that a
/// volume in Properties (Collision Volume: a Box, Triggered By: Only Characters).
class EventZone : public nos::Actor {
public:
    static constexpr bool ticks = false;

    /// The object to tell.
    nos::Entity target;
    /// And every object with this tag, e.g. "Door" (set in their Details).
    std::string tag;
    /// What to tell it, e.g. "close" for a Door.
    std::string event = "open";
    /// A prefab to add then, e.g. something that falls from a shelf.
    std::string prefab;
    /// Where the prefab goes, turned as it is (an Empty placed for it); none
    /// puts it on the floor under the zone, turned as the zone is.
    nos::Entity prefab_at;
    /// A thing that simulates physics, thrown toward the player then (level
    /// with the ground, a little up).
    nos::Entity push;
    /// How fast it's thrown, whatever it weighs.
    float push_speed = 2.0f;
    /// How long to wait first.
    float delay = 0.0f;
    /// Only the first time the player walks in.
    bool once = true;

    static void fields(nos::Fields<EventZone>& f) {
        f.add("target", &EventZone::target);
        f.add("tag", &EventZone::tag);
        f.add("event", &EventZone::event);
        f.add("prefab", &EventZone::prefab).asset(nos::AssetKind::Prefab);
        f.add("prefab_at", &EventZone::prefab_at);
        f.add("push", &EventZone::push);
        f.add("push_speed", &EventZone::push_speed).units(nos::Unit::MetresPerSecond).clamp_min(0);
        f.add("delay", &EventZone::delay).units(nos::Unit::Seconds).clamp_min(0);
        f.add("once", &EventZone::once);
    }

    void on_overlap_begin(nos::Entity other) override;

private:
    /// Tells the target and the tagged objects, adds the prefab and throws
    /// `push`, `delay` seconds after the player walked in.
    void fire();
    /// Throws `push` toward the player at `push_speed`.
    void throw_at_player();

    bool done = false;
};
