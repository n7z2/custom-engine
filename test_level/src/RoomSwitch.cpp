#include "RoomSwitch.h"

void RoomSwitch::tick(ps2::Context& ctx) {
    static const char* const keys[] = {"1", "2", "3", "4", "5", "6", "7", "8", "9"};
    int room = -1;
    for (int i = 0; i < 9; i++) {
        if (ctx.key_just_pressed(keys[i])) {
            room = i;
            break;
        }
    }
    if (room < 0 || room >= rooms) {
        return;
    }
    ps2::Entity player = ctx.player();
    if (auto transform = ctx.transform_of(player)) {
        transform->translation.x += (room - current) * spacing;
        ctx.set_transform_of(player, *transform);
        current = room;
    }
}
