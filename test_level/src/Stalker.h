#pragma once
#include <ps2/actor.hpp>

/// Follows the player, but only while they aren't looking. Sends them back to
/// the start when it reaches them. Waits for the event "wake" if `asleep`.
class Stalker : public ps2::Character {
public:
    float speed = 3.0f;
    /// Notices the player within this many metres.
    float notice_distance = 15.0f;
    bool asleep = false;

    static void fields(ps2::Fields<Stalker>& f) {
        f.add("speed", &Stalker::speed);
        f.add("notice_distance", &Stalker::notice_distance);
        f.add("asleep", &Stalker::asleep);
    }

    void begin_play(ps2::Context& ctx) override;
    void on_event(ps2::Context& ctx, const std::string& event, ps2::Entity from) override;
    void tick(ps2::Context& ctx) override;

private:
    std::optional<ps2::Vec3> player_start;
};
