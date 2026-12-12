#include "Keypad.h"

void Keypad::on_event(ps2::Context& ctx, const std::string& event, ps2::Entity) {
    const std::string pressed = "Clicked Key";
    if (event.rfind(pressed, 0) != 0 || event.size() != pressed.size() + 1) {
        return;
    }
    char key = event.back();
    if (key == '*') {
        typed.clear();
        return;
    }
    if (key < '0' || key > '9') {
        return;
    }
    typed += key;
    ctx.play_sound(key_sound);
    if (typed.size() < code.size()) {
        return;
    }
    if (typed == code) {
        ps2::Entity target = ctx.find(door);
        ctx.send(target, "unlock");
        ctx.send(target, "open");
        ctx.play_sound(right_sound);
    } else {
        ctx.play_sound(wrong_sound);
    }
    typed.clear();
}
