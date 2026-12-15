#pragma once
#include <ps2/actor.hpp>

/// A code keypad, on a Panel placed in the level (Add > Things > Panel): it makes
/// its own widget on the panel from code, a display over a grid of keys "1" to
/// "9", "*", "0" and "#". Pressing a key (with E, by Hands' widget pointer) types
/// it, and what's typed shows in the display. The right code unlocks `door`,
/// which the player then opens; "*" starts again.
///
/// Sizes are in the panel's own pixels (its Sharpness lines high: 240 in the
/// Apartment).
class Keypad : public ps2::Actor {
public:
    std::string code = "1999";
    /// The door it unlocks, chosen in Details (only a Door).
    ps2::Entity door;
    /// Sound files or folders.
    std::string key_sound;
    std::string right_sound;
    std::string wrong_sound;

    static void fields(ps2::Fields<Keypad>& f) {
        f.add("code", &Keypad::code).tooltip("The keys to press, in order, to unlock the door.");
        f.add("door", &Keypad::door, "Door").tooltip("The door it unlocks (only a Door).");
        f.add("key_sound", &Keypad::key_sound).tooltip("Played for each key pressed: a sound file or folder.").asset(ps2::AssetKind::Sound);
        f.add("right_sound", &Keypad::right_sound).tooltip("Played when the code is right.").asset(ps2::AssetKind::Sound);
        f.add("wrong_sound", &Keypad::wrong_sound).tooltip("Played when the code is wrong.").asset(ps2::AssetKind::Sound);
    }

    void on_begin() override;

private:
    std::string typed;
    /// The text in the display.
    ps2::Entity display;

    /// The display and the keys, on this panel.
    void make_widget();
    void press(char key);
};
