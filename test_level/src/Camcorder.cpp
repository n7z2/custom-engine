#include "Camcorder.h"

#include <cstdio>

void Camcorder::on_begin() {
    int h = 0, m = 0, s = 0;
    if (std::sscanf(start.c_str(), "%d:%d:%d", &h, &m, &s) != 3) {
        log.warning("start is not HH:MM:SS: " + start);
    }
    seconds = static_cast<float>(h * 3600 + m * 60 + s);
    showing = -1;
    shown = widgets.show(widget);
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
    widgets.set_part_text(shown, clock, text);
}

void Camcorder::on_end() {
    widgets.hide(shown);
}
