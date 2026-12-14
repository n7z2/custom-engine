#include "Camcorder.h"

#include <cstdio>

namespace {
const ps2::Colour bone{0.95f, 0.95f, 0.9f};
}

void Camcorder::on_begin() {
    int h = 0, m = 0, s = 0;
    if (std::sscanf(start.c_str(), "%d:%d:%d", &h, &m, &s) != 3) {
        log.warning("start is not HH:MM:SS: " + start);
    }
    seconds = static_cast<float>(h * 3600 + m * 60 + s);
    showing = -1;
    make_widget();
}

void Camcorder::make_widget() {
    root = widgets.create_on_screen();

    ps2::Entity name = add_text(root, "Label", label);
    widgets.set_anchor(name, ps2::Anchor::TopLeft);
    widgets.set_position(name, 16.0f, 16.0f);

    // The red dot blinks while recording, as on a real camcorder.
    ps2::Entity rec = widgets.add(root, ps2::WidgetType::Row, "Rec");
    widgets.set_anchor(rec, ps2::Anchor::TopRight);
    widgets.set_position(rec, -16.0f, 16.0f);
    widgets.set_gap(rec, 6.0f, 0.0f);
    ps2::Entity dot = widgets.add(rec, ps2::WidgetType::Box, "RecDot");
    widgets.set_size(dot, 12.0f, 12.0f);
    widgets.set_alignment(dot, ps2::Align::Start, ps2::Align::Centre);
    widgets.set_colour(dot, {0.9f, 0.08f, 0.05f});
    widgets.set_corners(dot, 6.0f);
    widgets.play_blink(dot, 1.0f, 0.6f);
    add_text(rec, "RecText", "REC");

    ps2::Entity time = widgets.add(root, ps2::WidgetType::Column, "Time");
    widgets.set_anchor(time, ps2::Anchor::BottomLeft);
    widgets.set_position(time, 16.0f, -16.0f);
    widgets.set_gap(time, 0.0f, 3.0f);
    clock = add_text(time, "Clock", "");
    add_text(time, "Date", date);

    add_battery();
}

ps2::Entity Camcorder::add_text(ps2::Entity parent, const std::string& name, const std::string& text) {
    ps2::Entity words = widgets.add(parent, ps2::WidgetType::Text, name);
    widgets.set_text(words, text);
    widgets.set_font(words, "", 18.0f);
    widgets.set_colour(words, bone);
    widgets.set_shadow(words, 1.5f, 1.5f);
    return words;
}

void Camcorder::add_battery() {
    ps2::Entity battery = widgets.add(root, ps2::WidgetType::Box, "Battery");
    widgets.set_anchor(battery, ps2::Anchor::BottomRight);
    widgets.set_position(battery, -16.0f, -16.0f);
    widgets.set_size(battery, 32.0f, 14.0f);
    widgets.set_padding(battery, 2.0f, 2.0f, 2.0f, 2.0f);
    widgets.set_colour(battery, {0.0f, 0.0f, 0.0f, 0.0f});
    widgets.set_edge(battery, 2.0f, bone);
    ps2::Entity cells = widgets.add(battery, ps2::WidgetType::Row, "Cells");
    widgets.set_alignment(cells, ps2::Align::Fill, ps2::Align::Fill);
    widgets.set_gap(cells, 2.0f, 0.0f);
    for (const char* name : {"Cell1", "Cell2", "Cell3"}) {
        ps2::Entity cell = widgets.add(cells, ps2::WidgetType::Image, name);
        widgets.set_alignment(cell, ps2::Align::Fill, ps2::Align::Fill);
        widgets.set_colour(cell, bone);
    }
}

void Camcorder::on_tick(float dt) {
    seconds += dt;
    long now = static_cast<long>(seconds) % (24 * 3600);
    if (now == showing) {
        return;
    }
    showing = now;
    char text[16];
    std::snprintf(text, sizeof text, "%02ld:%02ld:%02ld", now / 3600, now / 60 % 60, now % 60);
    // Changed in place: nothing is built again.
    widgets.set_text(clock, text);
}

void Camcorder::on_end() {
    widgets.remove(root);
}
