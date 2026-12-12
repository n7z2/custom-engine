#pragma once
#include <ps2/actor.hpp>

/// Keys 1 to 9 move the player to the same spot in another copy of a room, to
/// compare them. The copies stand next to each other along X.
class RoomSwitch : public ps2::Actor {
public:
    /// Metres from one copy to the next.
    float spacing = 30.0f;
    /// How many there are.
    int rooms = 3;

    static void fields(ps2::Fields<RoomSwitch>& f) {
        f.add("spacing", &RoomSwitch::spacing);
        f.add("rooms", &RoomSwitch::rooms);
    }

    void tick(ps2::Context& ctx) override;

private:
    int current = 0;
};
