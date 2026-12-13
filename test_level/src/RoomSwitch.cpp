#include "RoomSwitch.h"

void RoomSwitch::on_tick(float) {
    static const char* const keys[] = {"1", "2", "3", "4", "5", "6", "7", "8", "9"};
    int room = -1;
    for (int i = 0; i < 9; i++) {
        if (input.just_pressed(keys[i])) {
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
