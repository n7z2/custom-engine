#include "ScreenOptions.h"

#include <cmath>
#include <cstdlib>
#include <sstream>
#include <vector>

namespace {
const ps2::Colour bone{0.95f, 0.95f, 0.9f};
}

void ScreenOptions::on_begin() {
    // Its keys are actions in its own mapping context. Alt+Enter stays two keys
    // read as they are (a chord, which actions don't have yet).
    input.bind_key("ScreenOptions", "OpenMenu", menu_key);
    input.bind_key("ScreenOptions", "NextRenderScale", "F10");
    input.bind_key("ScreenOptions", "NextWindowSize", "F11");
    input.add_context("ScreenOptions");
    open = false;
    make_menu();
    if (start_open) open_menu();
}

void ScreenOptions::on_tick(float) {
    // While the menu is open the game reads no keys: BACK closes it.
    if (open) return;
    if (input.action_started("OpenMenu")) {
        open_menu();
        return;
    }
    if (input.is_down("Alt") && input.just_pressed("Enter")) {
        bool windowed = settings.window_mode() == ps2::WindowMode::Windowed;
        settings.set_window_mode(windowed ? ps2::WindowMode::Borderless : ps2::WindowMode::Windowed);
        settings.apply();
        log.info(windowed ? "Borderless full screen" : "In a window");
    }
    if (input.action_started("NextRenderScale")) next_render_scale();
    if (input.action_started("NextWindowSize")) next_window_size();
}

ps2::Entity ScreenOptions::add_text(ps2::Entity parent, const std::string& text, float size) {
    ps2::Entity words = widgets.add(parent, ps2::WidgetType::Text, text);
    widgets.set_text(words, text);
    widgets.set_font(words, "", size);
    widgets.set_colour(words, bone);
    return words;
}

ps2::Entity ScreenOptions::add_row(ps2::Entity column, const std::string& label) {
    ps2::Entity row = widgets.add(column, ps2::WidgetType::Row, label + " Row");
    widgets.set_gap(row, 8.0f, 0.0f);
    widgets.set_alignment(row, ps2::Align::Fill, ps2::Align::Start);
    ps2::Entity name = add_text(row, label);
    widgets.set_size(name, 124.0f, 0.0f);
    widgets.set_alignment(name, ps2::Align::Start, ps2::Align::Centre);
    return row;
}

void ScreenOptions::make_menu() {
    // A dark panel at the left, over everything else on the screen.
    ps2::Entity root = widgets.create_on_screen(10);
    menu = widgets.add(root, ps2::WidgetType::Box, "Options");
    widgets.set_anchor(menu, ps2::Anchor::Left);
    widgets.set_position(menu, 24.0f, 0.0f);
    widgets.set_size(menu, 292.0f, 0.0f);
    widgets.set_padding(menu, 12.0f, 12.0f, 12.0f, 12.0f);
    widgets.set_colour(menu, {0.05f, 0.05f, 0.07f, 0.9f});
    widgets.set_edge(menu, 1.0f, bone);
    widgets.set_visible(menu, false);
    ps2::Entity column = widgets.add(menu, ps2::WidgetType::Column, "Lines");
    widgets.set_gap(column, 0.0f, 10.0f);
    widgets.set_alignment(column, ps2::Align::Fill, ps2::Align::Start);
    add_text(column, "OPTIONS", 20.0f);

    full_screen = widgets.add(add_row(column, "FULL SCREEN"), ps2::WidgetType::CheckBox, "FullScreen");
    widgets.set_alignment(full_screen, ps2::Align::Start, ps2::Align::Centre);
    widgets.on_check_changed(full_screen, [this](bool on) {
        settings.set_window_mode(on ? ps2::WindowMode::Borderless : ps2::WindowMode::Windowed);
        settings.apply();
    });

    vsync = widgets.add(add_row(column, "VSYNC"), ps2::WidgetType::CheckBox, "Vsync");
    widgets.set_alignment(vsync, ps2::Align::Start, ps2::Align::Centre);
    widgets.on_check_changed(vsync, [this](bool on) {
        settings.set_vsync_enabled(on);
        settings.apply();
    });

    render_scale = widgets.add(add_row(column, "RENDER SCALE"), ps2::WidgetType::Slider, "RenderScale");
    widgets.set_alignment(render_scale, ps2::Align::Start, ps2::Align::Centre);
    widgets.set_range(render_scale, 0.25f, 1.0f, 0.05f);
    widgets.set_colour(render_scale, {0.8f, 0.2f, 0.15f});
    widgets.on_value_changed(render_scale, [this](float scale) {
        settings.set_render_scale(scale);
        settings.apply();
    });

    fps_limit = widgets.add(add_row(column, "FPS LIMIT"), ps2::WidgetType::TextBox, "FpsLimit");
    widgets.set_alignment(fps_limit, ps2::Align::Start, ps2::Align::Centre);
    widgets.set_padding(fps_limit, 4.0f, 2.0f, 4.0f, 2.0f);
    widgets.set_hint(fps_limit, "NO LIMIT");
    widgets.set_max_length(fps_limit, 3);
    widgets.on_text_committed(fps_limit, [this](const std::string& typed, ps2::TextCommit how) {
        // Escape leaves the limit as it was.
        if (how == ps2::TextCommit::Escape) show_settings();
        else use_fps_limit(typed);
    });

    // The monitor's window sizes, in a list that scrolls.
    add_text(column, "WINDOW SIZE");
    ps2::Entity sizes = widgets.add(column, ps2::WidgetType::ScrollBox, "WindowSizes");
    widgets.set_gap(sizes, 0.0f, 4.0f);
    widgets.set_alignment(sizes, ps2::Align::Fill, ps2::Align::Start);
    widgets.set_size(sizes, 0.0f, 64.0f);
    for (ps2::UVec2 size : window_sizes()) {
        std::string name = std::to_string(size.x) + " X " + std::to_string(size.y);
        ps2::Entity button = widgets.add(sizes, ps2::WidgetType::Button, "Size " + name);
        // A line of the list, lit under the mouse.
        widgets.set_alignment(button, ps2::Align::Fill, ps2::Align::Start);
        widgets.set_padding(button, 4.0f, 0.0f, 4.0f, 0.0f);
        widgets.set_button_colours(button, {0.0f, 0.0f, 0.0f, 0.0f}, {0.3f, 0.3f, 0.32f}, {0.15f, 0.15f, 0.17f});
        widgets.set_edge(button, 0.0f, bone);
        add_text(button, name);
        widgets.on_clicked(button, [this, size] { use_window_size(size); });
    }

    ps2::Entity back = widgets.add(column, ps2::WidgetType::Button, "Back");
    widgets.set_alignment(back, ps2::Align::End, ps2::Align::Start);
    widgets.set_padding(back, 10.0f, 3.0f, 10.0f, 3.0f);
    add_text(back, "BACK");
    widgets.on_clicked(back, [this] { close_menu(); });
}

void ScreenOptions::open_menu() {
    open = true;
    show_settings();
    widgets.set_visible(menu, true);
    // The mouse for the menu, the keys for nothing else (Unreal: SetInputMode UI only).
    input.set_mode(ps2::InputMode::Widgets);
    input.set_mouse_cursor_visible(true);
}

void ScreenOptions::close_menu() {
    open = false;
    widgets.set_visible(menu, false);
    input.set_mouse_cursor_visible(false);
    input.set_mode(ps2::InputMode::Game);
}

void ScreenOptions::show_settings() {
    widgets.set_checked(full_screen, settings.window_mode() != ps2::WindowMode::Windowed);
    widgets.set_checked(vsync, settings.vsync_enabled());
    widgets.set_value(render_scale, settings.render_scale());
    float limit = settings.frame_rate_limit();
    widgets.set_text(fps_limit, limit > 0.0f ? std::to_string(static_cast<int>(std::lround(limit))) : "");
}

void ScreenOptions::use_fps_limit(const std::string& typed) {
    char* end = nullptr;
    float limit = std::strtof(typed.c_str(), &end);
    if (typed.empty()) limit = 0.0f;
    else if (end == typed.c_str() || *end != '\0' || limit < 0.0f) limit = settings.frame_rate_limit();  // not a number: as it was
    settings.set_frame_rate_limit(limit);
    settings.apply();
    show_settings();
}

std::vector<ps2::UVec2> ScreenOptions::window_sizes() {
    ps2::UVec2 desktop = settings.desktop_resolution();
    std::vector<ps2::UVec2> sizes;
    for (ps2::UVec2 size : settings.supported_resolutions()) {
        if (size.x < desktop.x && size.y < desktop.y) sizes.push_back(size);
    }
    if (sizes.empty()) sizes = {{1280, 720}, {1600, 900}, {1920, 1080}};
    return sizes;
}

void ScreenOptions::use_window_size(ps2::UVec2 size) {
    settings.set_screen_resolution(size);
    settings.set_window_mode(ps2::WindowMode::Windowed);
    settings.apply();
    widgets.set_checked(full_screen, false);
    log.info("Window " + std::to_string(size.x) + " x " + std::to_string(size.y));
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
    std::vector<ps2::UVec2> sizes = window_sizes();
    ps2::UVec2 now = settings.screen_resolution();
    ps2::UVec2 next = sizes.front();
    for (ps2::UVec2 size : sizes) {
        if (size.x * size.y > now.x * now.y) {
            next = size;
            break;
        }
    }
    use_window_size(next);
}
