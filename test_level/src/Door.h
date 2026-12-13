#pragma once
#include <ps2/actor.hpp>

/// Swings open and shut on the event "use" (sent by Hands when the player
/// presses E on it), away from whoever sent it; also on "open", "close", "lock"
/// and "unlock". Tagged "Open" while open. Attach it to a door-shaped object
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
        f.add("angle", &Door::angle);
        f.add("speed", &Door::speed);
        f.add("hinge", &Door::hinge);
        f.add("locked", &Door::locked);
        f.add("open_sound", &Door::open_sound);
        f.add("close_sound", &Door::close_sound);
        f.add("locked_sound", &Door::locked_sound);
    }

    void begin_play(ps2::Context& ctx) override;
    void on_event(ps2::Context& ctx, const std::string& event, ps2::Entity from) override;
    void tick(ps2::Context& ctx) override;

private:
    // Not in `fields`: only used while playing; the editor doesn't show them.
    bool open = false;
    bool backwards = false;
    bool tagged_open = false;
    float current = 0.0f;
    ps2::Transform closed;

    void use(ps2::Context& ctx, ps2::Entity by);
};
