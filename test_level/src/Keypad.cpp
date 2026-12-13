#include "Keypad.h"

void Keypad::on_event(ps2::Context& ctx, const std::string& event, ps2::Entity) {
    const std::string pressed = "Clicked Key";
    if (event.rfind(pressed, 0) != 0 || event.size() != pressed.size() + 1) {
        return;
    }
    char key = event.back();
    if (key == '*') {
        typed.clear();
        ctx.set_text(ctx.entity(), "Code", typed);
        return;
    }
    if (key < '0' || key > '9') {
        return;
    }
    if (typed.size() >= code.size()) {
        typed.clear(); // the last try was shown until a key was pressed
    }
    typed += key;
    ctx.play_sound(key_sound);
    ctx.set_text(ctx.entity(), "Code", typed);
    if (typed.size() < code.size()) {
        return;
    }
    if (typed == code) {
        ctx.send(ctx.find(door), "unlock");
        ctx.play_sound(right_sound);
    } else {
        ctx.play_sound(wrong_sound);
    }
}
