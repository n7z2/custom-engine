#pragma once
#include <ps2/actor.hpp>

/// Swings open and shut on the event "use" (sent by Hands when the player
/// presses E on it), away from whoever sent it; also on "open", "close", "lock"
/// and "unlock". Tagged "Open" while open. Waits while something solid (a
/// person) is in its way, instead of swinging through them: a collision volume
/// it gives itself where it sweeps tells it. Attach it to a door-shaped object
/// tagged "Door".
class Door : public ps2::Actor {
public:
    /// Degrees it opens.
    float angle = 95.0f;
    /// Degrees per second.
    float speed = 140.0f;
    /// Where the hinge is, in metres to the side of the object's position.
    float hinge = 0.5f;
    bool locked = false;
    /// Sound files or folders.
    std::string open_sound;
    std::string close_sound;
    std::string locked_sound;

    static void fields(ps2::Fields<Door>& f) {
        f.add("angle", &Door::angle).tooltip("Degrees it opens.").units(ps2::Unit::Degrees).clamp_min(0).clamp_max(180);
        f.add("speed", &Door::speed).tooltip("Degrees per second.").units(ps2::Unit::DegreesPerSecond).clamp_min(1);
        f.add("hinge", &Door::hinge)
            .tooltip("Where the hinge is, in metres to the side of the object's position.")
            .units(ps2::Unit::Metres);
        f.add("locked", &Door::locked).tooltip("Doesn't open for the player until it gets the event \"unlock\".");
        f.add("open_sound", &Door::open_sound).tooltip("Played as it opens: a sound file or folder.").asset(ps2::AssetKind::Sound);
        f.add("close_sound", &Door::close_sound).tooltip("Played as it shuts: a sound file or folder.").asset(ps2::AssetKind::Sound);
        f.add("locked_sound", &Door::locked_sound)
            .tooltip("Played when the player tries it while it's locked: a sound file or folder.")
            .asset(ps2::AssetKind::Sound);
    }

    void on_begin() override;
    void on_event(const std::string& name, ps2::Entity from) override;
    void on_tick(float dt) override;

private:
    // Not in `fields`: only used while playing; the editor doesn't show them.
    bool open = false;
    bool backwards = false;
    bool tagged_open = false;
    float current = 0.0f;
    ps2::Transform closed;

    /// Where it would be `degrees` open.
    ps2::Transform at_angle(float degrees) const;

    void use(ps2::Entity by);
};
