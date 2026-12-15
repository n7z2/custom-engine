#include "Keypad.h"

void Keypad::on_begin() {
    typed.clear();
    make_widget();
}

void Keypad::make_widget() {
    const ps2::Colour bone{0.95f, 0.95f, 0.9f};
    ps2::Entity root = widgets.create_on_panel(self);
    if (!root) {
        log.warning("Keypad: put it on a Panel");
        return;
    }
    // A dark case with a thin edge, in the middle of the panel.
    ps2::Entity body = widgets.add(root, ps2::WidgetType::Box, "Case");
    widgets.set_anchor(body, ps2::Anchor::Centre);
    widgets.set_size(body, 78.0f, 0.0f);
    widgets.set_padding(body, 5.0f, 5.0f, 5.0f, 5.0f);
    widgets.set_colour(body, {0.08f, 0.09f, 0.08f, 0.92f});
    widgets.set_edge(body, 1.0f, {0.5f, 0.55f, 0.5f});
    widgets.set_corners(body, 2.0f);
    ps2::Entity column = widgets.add(body, ps2::WidgetType::Column, "Column");
    widgets.set_gap(column, 0.0f, 4.0f);
    widgets.set_alignment(column, ps2::Align::Fill, ps2::Align::Start);

    // The display: what's typed, in green.
    ps2::Entity screen = widgets.add(column, ps2::WidgetType::Box, "Display");
    widgets.set_alignment(screen, ps2::Align::Fill, ps2::Align::Start);
    widgets.set_size(screen, 0.0f, 15.0f);
    widgets.set_padding(screen, 3.0f, 2.0f, 3.0f, 2.0f);
    widgets.set_colour(screen, {0.0f, 0.05f, 0.0f});
    widgets.set_edge(screen, 0.5f, {0.3f, 0.5f, 0.3f});
    display = widgets.add(screen, ps2::WidgetType::Text, "Code");
    widgets.set_alignment(display, ps2::Align::Centre, ps2::Align::Centre);
    widgets.set_font(display, "", 10.0f);
    widgets.set_colour(display, {0.4f, 1.0f, 0.4f});

    // The keys, three to a row.
    ps2::Entity keys = widgets.add(column, ps2::WidgetType::Grid, "Keys");
    widgets.set_columns(keys, 3);
    widgets.set_gap(keys, 2.0f, 2.0f);
    widgets.set_alignment(keys, ps2::Align::Fill, ps2::Align::Start);
    for (char key : std::string("123456789*0#")) {
        ps2::Entity button = widgets.add(keys, ps2::WidgetType::Button, std::string("Key") + key);
        widgets.set_alignment(button, ps2::Align::Fill, ps2::Align::Start);
        widgets.set_size(button, 0.0f, 18.0f);
        widgets.set_button_colours(button, {0.18f, 0.2f, 0.18f}, {0.3f, 0.34f, 0.3f}, {0.1f, 0.1f, 0.1f});
        widgets.set_edge(button, 0.5f, {0.6f, 0.65f, 0.6f});
        widgets.set_corners(button, 1.5f);
        ps2::Entity label = widgets.add(button, ps2::WidgetType::Text, "Label");
        widgets.set_alignment(label, ps2::Align::Centre, ps2::Align::Centre);
        widgets.set_font(label, "", 10.0f);
        widgets.set_colour(label, bone);
        widgets.set_text(label, std::string(1, key));
        widgets.on_clicked(button, [this, key] { press(key); });
    }
}

void Keypad::press(char key) {
    if (key == '*') {
        typed.clear();
        widgets.set_text(display, typed);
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
    widgets.set_text(display, typed);
    if (typed.size() < code.size()) {
        return;
    }
    if (typed == code) {
        if (door) {
            events.send(door, "unlock");
        }
        sound.play(right_sound);
    } else {
        sound.play(wrong_sound);
    }
}
