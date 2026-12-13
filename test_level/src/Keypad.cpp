#include "Keypad.h"

void Keypad::on_event(const std::string& name, ps2::Entity) {
    const std::string pressed = "Clicked Key";
    if (name.rfind(pressed, 0) != 0 || name.size() != pressed.size() + 1) {
        return;
    }
    char key = name.back();
    if (key == '*') {
        typed.clear();
        widgets.set_part_text(self, "Code", typed);
        return;
    }
    if (key < '0' || key > '9') {
        return;
    }
    if (typed.size() >= code.size()) {
        typed.clear(); // the last try was shown until a key was pressed
    }
    typed += key;
    sound.play(key_sound);
    widgets.set_part_text(self, "Code", typed);
    if (typed.size() < code.size()) {
        return;
    }
    if (typed == code) {
        events.send(world.find(door), "unlock");
        sound.play(right_sound);
    } else {
        sound.play(wrong_sound);
    }
}
