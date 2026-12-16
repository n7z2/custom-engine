#pragma once
#include <nos/actor.hpp>

/// Keys 1 to 9 move the player to the same spot in another copy of a room, to
/// compare them. The copies stand next to each other along X. The keys are the
/// input actions "Room1" to "Room9" in the project's mapping context
/// "RoomSwitch" (Project Settings > Input), which is off as play starts and
/// turned on here (input.add_context).
class RoomSwitch : public nos::Actor {
public:
    /// From one copy to the next.
    float spacing = 30.0f;
    /// How many there are.
    int rooms = 3;

    static void fields(nos::Fields<RoomSwitch>& f) {
        f.add("spacing", &RoomSwitch::spacing).units(nos::Unit::Metres);
        f.add("rooms", &RoomSwitch::rooms).clamp_min(1);
    }

    void on_begin() override;
    void on_tick(float dt) override;

private:
    int current = 0;
};
