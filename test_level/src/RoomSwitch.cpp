#include "RoomSwitch.h"

#include <string>

void RoomSwitch::on_begin() {
    // "Room1" to "Room9", bound to the keys 1 to 9.
    for (int i = 1; i <= 9; i++) {
        input.bind_key("RoomSwitch", "Room" + std::to_string(i), std::to_string(i));
    }
    input.add_context("RoomSwitch");
}

void RoomSwitch::on_tick(float) {
    int room = -1;
    for (int i = 0; i < 9; i++) {
        if (input.action_started("Room" + std::to_string(i + 1))) {
            room = i;
            break;
        }
    }
    if (room < 0 || room >= rooms) {
        return;
    }
    ps2::Entity player = world.player_pawn();
    if (auto at = transform.get_of(player)) {
        at->translation.x += (room - current) * spacing;
        transform.set_of(player, *at);
        current = room;
    }
}
