#include "Camcorder.h"

#include <cstdio>

void Camcorder::begin_play(ps2::Context& ctx) {
    int h = 0, m = 0, s = 0;
    if (std::sscanf(start.c_str(), "%d:%d:%d", &h, &m, &s) != 3) {
        ctx.warn("start is not HH:MM:SS: " + start);
    }
    seconds = static_cast<float>(h * 3600 + m * 60 + s);
    showing = -1;
    shown = ctx.show_widget(widget);
}

void Camcorder::tick(ps2::Context& ctx) {
    seconds += ctx.dt();
    long now = static_cast<long>(seconds) % (24 * 3600);
    if (now == showing) {
        return;
    }
    showing = now;
    char text[16];
    std::snprintf(text, sizeof text, "%02ld:%02ld:%02ld", now / 3600, now / 60 % 60, now % 60);
    ctx.set_text(shown, clock, text);
}

void Camcorder::end_play(ps2::Context& ctx) {
    ctx.hide_widget(shown);
}
