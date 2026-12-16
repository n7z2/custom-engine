#pragma once
#include <nos/actor.hpp>

/// Follows the player, but only while they aren't looking. Sends them back to
/// the start when it reaches them. Waits for the event "wake" if `asleep`.
class Stalker : public nos::Character {
public:
    /// How fast it walks.
    float speed = 3.0f;
    /// Notices the player within this distance.
    float notice_distance = 15.0f;
    /// Waits for the event "wake".
    bool asleep = false;

    static void fields(nos::Fields<Stalker>& f) {
        f.add("speed", &Stalker::speed).units(nos::Unit::MetresPerSecond).clamp_min(0);
        f.add("notice_distance", &Stalker::notice_distance).units(nos::Unit::Metres).clamp_min(0);
        f.add("asleep", &Stalker::asleep);
    }

    void on_begin() override;
    void on_event(const std::string& name, nos::Entity from) override;
    void on_tick(float dt) override;
    void on_move_done(nos::MoveEnd how) override;

private:
    std::optional<nos::Vec3> player_start;
    /// A move toward the player is under way.
    bool chasing = false;
};
