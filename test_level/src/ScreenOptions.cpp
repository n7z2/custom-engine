#include "ScreenOptions.h"

#include <cmath>
#include <sstream>
#include <vector>

void ScreenOptions::on_tick(float) {
    if (input.is_down("Alt") && input.just_pressed("Enter")) {
        bool windowed = settings.window_mode() == ps2::WindowMode::Windowed;
        settings.set_window_mode(windowed ? ps2::WindowMode::Borderless : ps2::WindowMode::Windowed);
        settings.apply();
        log.info(windowed ? "Borderless full screen" : "In a window");
    }
    if (input.just_pressed("F10")) next_render_scale();
    if (input.just_pressed("F11")) next_window_size();
}

void ScreenOptions::next_render_scale() {
    std::vector<float> list;
    std::istringstream in(scales);
    for (float scale; in >> scale;) list.push_back(scale);
    if (list.empty()) return;
    // The one after the closest to what's chosen now.
    float now = settings.render_scale();
    size_t closest = 0;
    for (size_t i = 1; i < list.size(); i++) {
        if (std::abs(list[i] - now) < std::abs(list[closest] - now)) closest = i;
    }
    settings.set_render_scale(list[(closest + 1) % list.size()]);
    settings.apply();
    std::ostringstream said;
    said << "Render scale " << settings.render_scale();
    log.info(said.str());
}

void ScreenOptions::next_window_size() {
    ps2::UVec2 desktop = settings.desktop_resolution();
    std::vector<ps2::UVec2> sizes;
    for (ps2::UVec2 size : settings.supported_resolutions()) {
        if (size.x < desktop.x && size.y < desktop.y) sizes.push_back(size);
    }
    if (sizes.empty()) sizes = {{1280, 720}, {1600, 900}, {1920, 1080}};
    ps2::UVec2 now = settings.screen_resolution();
    ps2::UVec2 next = sizes.front();
    for (ps2::UVec2 size : sizes) {
        if (size.x * size.y > now.x * now.y) {
            next = size;
            break;
        }
    }
    settings.set_screen_resolution(next);
    settings.set_window_mode(ps2::WindowMode::Windowed);
    settings.apply();
    log.info("Window " + std::to_string(next.x) + " x " + std::to_string(next.y));
}
