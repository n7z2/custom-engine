// A class only for tests/classes.rs, not one of the Apartment's: when it begins
// it makes, from code, a text with an outline, a box with an edge and corners,
// a button with its own colours, a check box, a slider and a text box with
// functions for their changes, and plays blinks, fades and moves. It tags
// itself with what the engine gave back:
// - "Checked", "Value7", "Text", "LongText" if is_checked, value and text read
//   back what was set (a slider's 6.6 on its step of 1 is 7);
// - "Animating" while the title fades, "Stopped" once the button's blink is
//   stopped;
// - when the player changes them: "Ticked" / "Unticked" (with "Kept" if
//   is_checked already says so), "Moved<n>", "Typed<text>/<text read back>",
//   "Sent<text><Enter, FocusLost or Escape>"; never "WrongKind" (a check box's
//   function given to the text box).
#include <string>

#include <nos/actor.hpp>

class Controls : public nos::Actor {
public:
    static constexpr bool ticks = false;

    void on_begin() override {
        nos::Entity root = widgets.create_on_screen(1);
        title = widgets.add(root, nos::WidgetType::Text, "Title");
        widgets.set_text(title, "REC");
        widgets.set_outline(title, 2.0f, {0.0f, 0.0f, 0.0f, 1.0f});
        nos::Entity frame = widgets.add(root, nos::WidgetType::Box, "Frame");
        widgets.set_edge(frame, 2.0f, {1.0f, 1.0f, 1.0f, 1.0f});
        widgets.set_corners(frame, 4.0f);
        nos::Entity ok = widgets.add(root, nos::WidgetType::Button, "Ok");
        widgets.set_button_colours(ok, {0.1f, 0.1f, 0.1f}, {0.5f, 0.5f, 0.5f}, {0.0f, 0.0f, 0.0f});

        check = widgets.add(root, nos::WidgetType::CheckBox, "Subtitles");
        widgets.set_checked(check, true);
        if (widgets.is_checked(check)) tags.add(self, "Checked");
        widgets.on_check_changed(check, [this](bool checked) {
            std::string kept = widgets.is_checked(check) == checked ? "Kept" : "";
            tags.add(self, (checked ? "Ticked" : "Unticked") + kept);
        });

        nos::Entity volume = widgets.add(root, nos::WidgetType::Slider, "Volume");
        widgets.set_range(volume, 0.0f, 10.0f, 1.0f);
        widgets.set_value(volume, 6.6f);
        if (widgets.value(volume) == 7.0f) tags.add(self, "Value7");
        widgets.on_value_changed(volume, [this](float value) {
            tags.add(self, "Moved" + std::to_string(static_cast<int>(value)));
        });

        name = widgets.add(root, nos::WidgetType::TextBox, "Name");
        widgets.set_hint(name, "YOUR NAME");
        widgets.set_max_length(name, 4);
        widgets.set_text(name, "ANN");
        if (widgets.text(name) == "ANN") tags.add(self, "Text");
        widgets.on_text_changed(name, [this](const std::string& text) {
            tags.add(self, "Typed" + text + "/" + widgets.text(name));
        });
        widgets.on_text_committed(name, [this](const std::string& text, nos::TextCommit how) {
            const char* why = how == nos::TextCommit::Enter       ? "Enter"
                              : how == nos::TextCommit::FocusLost ? "FocusLost"
                                                                  : "Escape";
            tags.add(self, "Sent" + text + why);
        });
        // The wrong kind of control: refused, never called.
        widgets.on_check_changed(name, [this](bool) { tags.add(self, "WrongKind"); });

        // Longer than the first try at reading it back.
        nos::Entity note = widgets.add(root, nos::WidgetType::Text, "Note");
        widgets.set_text(note, std::string(100, 'x'));
        if (widgets.text(note) == std::string(100, 'x')) tags.add(self, "LongText");

        widgets.set_opacity(frame, 0.5f);
        widgets.set_translation(title, {10.0f, 0.0f});
        widgets.play_fade(title, 1.0f, 0.0f, 2.0f, nos::Ease::Out);
        widgets.play_move(frame, {0.0f, 0.0f}, {0.0f, 40.0f}, 1.0f, nos::Ease::InOut);
        widgets.play_blink(ok, 1.0f);
        if (widgets.is_animating(title)) tags.add(self, "Animating");
        widgets.stop_animations(ok);
        if (!widgets.is_animating(ok)) tags.add(self, "Stopped");
    }

private:
    nos::Entity title;
    nos::Entity check;
    nos::Entity name;
};

extern "C" const NosClass* const* controls_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Controls)};
    *count = 1;
    return list;
}
