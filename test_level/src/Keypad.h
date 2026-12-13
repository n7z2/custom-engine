#pragma once
#include <ps2/actor.hpp>

/// A code keypad, on an object showing the keypad widget (Add > Things > Widget).
/// Its keys are buttons named "Key0" to "Key9" and "Key*"; pressing one with E
/// sends this class "Clicked Key5". What's typed shows in the part "Code". The
/// right code unlocks `door`, which the player then opens; "*" starts again.
class Keypad : public ps2::Actor {
public:
    std::string code = "1999";
    /// The name of the door object it unlocks.
    std::string door;
    /// Sound files or folders.
    std::string key_sound;
    std::string right_sound;
    std::string wrong_sound;

    static void fields(ps2::Fields<Keypad>& f) {
        f.add("code", &Keypad::code);
        f.add("door", &Keypad::door);
        f.add("key_sound", &Keypad::key_sound);
        f.add("right_sound", &Keypad::right_sound);
        f.add("wrong_sound", &Keypad::wrong_sound);
    }

    void on_event(ps2::Context& ctx, const std::string& event, ps2::Entity from) override;

private:
    std::string typed;
};
