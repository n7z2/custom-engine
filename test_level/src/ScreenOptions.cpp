#include "ScreenOptions.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdlib>
#include <optional>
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
    if (start_open) {
        open_menu();
        // A CONTROLS line waiting for its key as play starts.
        for (size_t i = 0; i < control_list.size(); i++) {
            if (control_list[i].name == start_rebinding) listen(static_cast<int>(i));
        }
    }
}

void ScreenOptions::on_tick(float) {
    // While the menu is open the game reads no keys: BACK closes it. Waiting
    // for a key to rebind with, the menu reads it. The keys shown follow what's
    // bound (a class binding its own after the menu opened).
    if (open) {
        if (listening >= 0) {
            use_pressed_key();
        } else if (!input.keys_just_pressed().empty()) {
            // A new press: the click that cancelled has had its say.
            cancelled_by_click = -1;
        }
        show_keys();
        return;
    }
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
    // Dark panels at the left, over everything else on the screen: the
    // options, and CONTROLS beside them, their tops in line.
    ps2::Entity root = widgets.create_on_screen(10);
    ps2::Entity panels = widgets.add(root, ps2::WidgetType::Row, "Panels");
    widgets.set_anchor(panels, ps2::Anchor::Left);
    widgets.set_position(panels, 24.0f, 0.0f);
    widgets.set_gap(panels, 12.0f, 0.0f);
    menu = widgets.add(panels, ps2::WidgetType::Box, "Options");
    widgets.set_alignment(menu, ps2::Align::Start, ps2::Align::Start);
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

    make_controls(panels);
}

void ScreenOptions::make_controls(ps2::Entity panels) {
    // A panel like the menu's, just right of it.
    controls_panel = widgets.add(panels, ps2::WidgetType::Box, "Controls");
    widgets.set_alignment(controls_panel, ps2::Align::Start, ps2::Align::Start);
    widgets.set_size(controls_panel, 292.0f, 0.0f);
    widgets.set_padding(controls_panel, 12.0f, 12.0f, 12.0f, 12.0f);
    widgets.set_colour(controls_panel, {0.05f, 0.05f, 0.07f, 0.9f});
    widgets.set_edge(controls_panel, 1.0f, bone);
    widgets.set_visible(controls_panel, false);
    ps2::Entity column = widgets.add(controls_panel, ps2::WidgetType::Column, "Control Lines");
    widgets.set_gap(column, 0.0f, 6.0f);
    widgets.set_alignment(column, ps2::Align::Fill, ps2::Align::Start);
    add_text(column, "CONTROLS", 20.0f);

    // "NAME:Context:Action[:x y z]", separated by commas.
    control_list.clear();
    std::istringstream list(controls);
    for (std::string line; std::getline(list, line, ',');) {
        std::vector<std::string> parts;
        std::istringstream fields(line);
        for (std::string part; std::getline(fields, part, ':');) {
            size_t first = part.find_first_not_of(' ');
            size_t last = part.find_last_not_of(' ');
            parts.push_back(first == std::string::npos ? "" : part.substr(first, last - first + 1));
        }
        if (parts.size() < 3 || parts[0].empty()) continue;
        Control control{parts[0], parts[1], parts[2], ps2::Vec3(1.0f, 0.0f, 0.0f), ps2::Entity(), ps2::Entity(), ""};
        if (parts.size() > 3) {
            std::istringstream value(parts[3]);
            value >> control.value.x >> control.value.y >> control.value.z;
        }
        control_list.push_back(control);
    }
    for (size_t i = 0; i < control_list.size(); i++) {
        Control& control = control_list[i];
        ps2::Entity row = add_row(column, control.name);
        ps2::Entity button = widgets.add(row, ps2::WidgetType::Button, "Rebind " + control.name);
        widgets.set_size(button, 132.0f, 0.0f);
        widgets.set_padding(button, 6.0f, 1.0f, 6.0f, 1.0f);
        widgets.set_alignment(button, ps2::Align::Start, ps2::Align::Centre);
        control.key_text = widgets.add(button, ps2::WidgetType::Text, "Key " + control.name);
        widgets.set_font(control.key_text, "", 16.0f);
        widgets.set_colour(control.key_text, bone);
        int index = static_cast<int>(i);
        control.button = button;
        widgets.on_clicked(button, [this, index] { listen(index); });
    }
    for (const char* line : {"CLICK ONE, THEN PRESS A KEY.", "MOUSE: CLICK OUTSIDE THE MENU.", "ESC OR A CLICK ON IT CANCELS."}) {
        ps2::Entity hint = add_text(column, line, 12.0f);
        widgets.set_colour(hint, {0.6f, 0.6f, 0.6f});
    }
}

std::vector<std::string> ScreenOptions::keys_of(const Control& control) {
    std::vector<std::string> keys;
    for (const std::string& key : input.keys_for_action(control.action)) {
        std::optional<ps2::Vec3> value = input.binding_value(control.context, control.action, key);
        if (value && (*value - control.value).length() < 0.001f) keys.push_back(key);
    }
    return keys;
}

void ScreenOptions::show_keys() {
    for (size_t i = 0; i < control_list.size(); i++) {
        Control& control = control_list[i];
        std::string shown;
        if (static_cast<int>(i) == listening) {
            shown = "PRESS A KEY";
        } else {
            for (const std::string& key : keys_of(control)) {
                if (!shown.empty()) shown += " / ";
                for (char c : key) shown += static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
            }
            if (shown.empty()) shown = "-";
        }
        if (shown != control.shown) {
            widgets.set_text(control.key_text, shown);
            control.shown = shown;
        }
    }
}

void ScreenOptions::listen(int index) {
    // The line whose wait the press of this click ended: clicking it again
    // cancels rather than waiting once more.
    bool again = index == cancelled_by_click;
    cancelled_by_click = -1;
    listening = again ? -1 : index;
    show_keys();
}

void ScreenOptions::use_pressed_key() {
    std::vector<std::string> pressed = input.keys_just_pressed();
    if (pressed.empty()) return;
    int index = listening;
    const Control& control = control_list[index];
    listening = -1;
    bool escape = std::find(pressed.begin(), pressed.end(), "Escape") != pressed.end();
    // A click on the menu itself (BACK, another line, this one again) isn't the
    // key: it cancels and goes on to what it's on. A mouse button is chosen by
    // clicking outside the menu (Unreal's key selector: a click elsewhere takes
    // its focus, so it stops waiting).
    bool on_menu = pressed.front() == "MouseLeft" && (widgets.is_hovered(menu) || widgets.is_hovered(controls_panel));
    if (on_menu) cancelled_by_click = index;
    if (!escape && !on_menu) {
        // The old keys off, the new one on with the value they gave. The key
        // pressed does nothing now: the game reads no keys while the menu is
        // open, and the keys held as it closes count once pressed again.
        const std::string& key = pressed.front();
        std::vector<std::string> old = keys_of(control);
        if (input.bind_key(control.context, control.action, key, control.value)) {
            for (const std::string& was : old) {
                if (was != key) input.unbind_key(control.context, control.action, was);
            }
            log.info(control.name + " is " + key);
        }
    }
}

void ScreenOptions::open_menu() {
    open = true;
    listening = -1;
    show_settings();
    show_keys();
    widgets.set_visible(menu, true);
    widgets.set_visible(controls_panel, true);
    // The mouse for the menu, the keys for nothing else (Unreal: SetInputMode UI only).
    input.set_mode(ps2::InputMode::Widgets);
    input.set_mouse_cursor_visible(true);
}

void ScreenOptions::close_menu() {
    open = false;
    listening = -1;
    widgets.set_visible(menu, false);
    widgets.set_visible(controls_panel, false);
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
