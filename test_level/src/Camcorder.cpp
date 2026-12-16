#include "Camcorder.h"

#include <cstdio>

namespace {
const nos::Colour bone{0.95f, 0.95f, 0.9f};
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

    nos::Entity name = add_text(root, "Label", label);
    widgets.set_anchor(name, nos::Anchor::TopLeft);
    widgets.set_position(name, 16.0f, 16.0f);

    // The red dot blinks while recording, as on a real camcorder.
    nos::Entity rec = widgets.add(root, nos::WidgetType::Row, "Rec");
    widgets.set_anchor(rec, nos::Anchor::TopRight);
    widgets.set_position(rec, -16.0f, 16.0f);
    widgets.set_gap(rec, 6.0f, 0.0f);
    nos::Entity dot = widgets.add(rec, nos::WidgetType::Box, "RecDot");
    widgets.set_size(dot, 12.0f, 12.0f);
    widgets.set_alignment(dot, nos::Align::Start, nos::Align::Centre);
    widgets.set_colour(dot, {0.9f, 0.08f, 0.05f});
    widgets.set_corners(dot, 6.0f);
    widgets.play_blink(dot, 1.0f, 0.6f);
    add_text(rec, "RecText", "REC");

    nos::Entity time = widgets.add(root, nos::WidgetType::Column, "Time");
    widgets.set_anchor(time, nos::Anchor::BottomLeft);
    widgets.set_position(time, 16.0f, -16.0f);
    widgets.set_gap(time, 0.0f, 3.0f);
    clock = add_text(time, "Clock", "");
    add_text(time, "Date", date);

    add_battery();
}

nos::Entity Camcorder::add_text(nos::Entity parent, const std::string& name, const std::string& text) {
    nos::Entity words = widgets.add(parent, nos::WidgetType::Text, name);
    widgets.set_text(words, text);
    widgets.set_font(words, "", 18.0f);
    widgets.set_colour(words, bone);
    widgets.set_shadow(words, 1.5f, 1.5f);
    return words;
}

void Camcorder::add_battery() {
    nos::Entity battery = widgets.add(root, nos::WidgetType::Box, "Battery");
    widgets.set_anchor(battery, nos::Anchor::BottomRight);
    widgets.set_position(battery, -16.0f, -16.0f);
    widgets.set_size(battery, 32.0f, 14.0f);
    widgets.set_padding(battery, 2.0f, 2.0f, 2.0f, 2.0f);
    widgets.set_colour(battery, {0.0f, 0.0f, 0.0f, 0.0f});
    widgets.set_edge(battery, 2.0f, bone);
    nos::Entity cells = widgets.add(battery, nos::WidgetType::Row, "Cells");
    widgets.set_alignment(cells, nos::Align::Fill, nos::Align::Fill);
    widgets.set_gap(cells, 2.0f, 0.0f);
    for (const char* name : {"Cell1", "Cell2", "Cell3"}) {
        nos::Entity cell = widgets.add(cells, nos::WidgetType::Image, name);
        widgets.set_alignment(cell, nos::Align::Fill, nos::Align::Fill);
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
