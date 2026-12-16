// A class only for tests/classes.rs, not one of the Apartment's: goes through
// the input group's modes and tags itself with what it saw:
// - "StartsInGame", "CursorHidden" and "Captured" (the mouse is the game's) as
//   play starts; "Widgets", "CursorShown" and "Freed" once it has set the
//   widgets' mode and the cursor (asking for the mouse there does nothing);
// - "SawW" if W is down (never in the widgets' mode);
// - after 0.5 s it gives the game its mode back ("Game"): a W held since
//   doesn't count until it's pressed again;
// - "SawE1", "SawE2"... for each frame E is down; each time it lets go of the
//   held keys, so a held E is seen once.
#include <nos/actor.hpp>

class InputProbe : public nos::Actor {
public:
    void on_begin() override {
        if (input.mode() == nos::InputMode::Game) tags.add(self, "StartsInGame");
        if (!input.is_mouse_cursor_visible()) tags.add(self, "CursorHidden");
        if (input.is_mouse_captured()) tags.add(self, "Captured");
        input.set_mode(nos::InputMode::Widgets);
        input.set_mouse_cursor_visible(true);
        input.set_mouse_captured(true);
        if (input.mode() == nos::InputMode::Widgets) tags.add(self, "Widgets");
        if (input.is_mouse_cursor_visible()) tags.add(self, "CursorShown");
        if (!input.is_mouse_captured()) tags.add(self, "Freed");
        timers.after(0.5f, [this] {
            input.set_mode(nos::InputMode::Game);
            input.set_mouse_cursor_visible(false);
            tags.add(self, "Game");
        });
    }

    void on_tick(float) override {
        if (input.is_down("W")) tags.add(self, "SawW");
        if (input.is_down("E")) {
            tags.add(self, "SawE" + std::to_string(++seen_e));
            input.release_held_keys();
        }
    }

private:
    int seen_e = 0;
};

extern "C" const NosClass* const* input_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(InputProbe)};
    *count = 1;
    return list;
}
