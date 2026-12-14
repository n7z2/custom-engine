// A class only for tests/classes.rs, not one of the Apartment's: the input
// group's actions and mapping contexts from C++. It tags itself with what it saw:
// - as it begins: "RefusesUnknownKeys" (binding a key with no such name says
//   false), "HasWalk" (its context is on), "UseOnF" (Use rebound from the left
//   mouse button to F, the only key keys_for_action gives);
// - "MoveLeft" / "MoveRight" while Move is down, by the sign of its value (A is
//   -1, D is +1 across);
// - "UseStarted", "UseCompleted"; when Use starts it turns on a "Car" context
//   over its own whose F is "Exit", and "ExitStarted" once Exit starts: not
//   with the F still held, only when it's pressed again. When Use is done it
//   turns its own context off ("WalkOff"), so Move does nothing after.
#include <ps2/actor.hpp>

class ActionProbe : public ps2::Actor {
public:
    void on_begin() override {
        input.bind_key("Walk", "Move", "A", ps2::Vec3(-1.0f, 0.0f, 0.0f));
        input.bind_key("Walk", "Move", "D", ps2::Vec3(1.0f, 0.0f, 0.0f));
        input.bind_key("Walk", "Use", "MouseLeft");
        input.bind_key("Walk", "Jump", "Space");
        input.unbind_action("Walk", "Jump");
        if (!input.bind_key("Walk", "Use", "Nothing")) tags.add(self, "RefusesUnknownKeys");
        input.add_context("Walk", 0);
        if (input.has_context("Walk")) tags.add(self, "HasWalk");
        if (input.unbind_key("Walk", "Use", "MouseLeft") && input.bind_key("Walk", "Use", "f")) {
            std::vector<std::string> keys = input.keys_for_action("Use");
            if (keys.size() == 1 && keys[0] == "F" && input.keys_for_action("Jump").empty()) tags.add(self, "UseOnF");
        }
    }

    void on_tick(float) override {
        if (input.is_action_down("Move")) tags.add(self, input.action_value("Move").x > 0.0f ? "MoveRight" : "MoveLeft");
        if (input.action_started("Use")) {
            tags.add(self, "UseStarted");
            input.bind_key("Car", "Exit", "F");
            input.add_context("Car", 1);
        }
        if (input.action_started("Exit")) tags.add(self, "ExitStarted");
        if (input.action_completed("Use")) {
            tags.add(self, "UseCompleted");
            input.remove_context("Walk");
            if (!input.has_context("Walk")) tags.add(self, "WalkOff");
        }
    }
};

extern "C" const Ps2Class* const* action_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(ActionProbe)};
    *count = 1;
    return list;
}
