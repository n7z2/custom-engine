#pragma once
#include <ps2/actor.hpp>

/// The Apartment's screen options: a menu over the view, opened with `menu_key`
/// (Tab), and keys. Each change is applied and saved for the player (engine:
/// `settings`).
///
/// The menu (made from code, over the player's view): FULL SCREEN and VSYNC
/// check boxes, a RENDER SCALE slider, an FPS LIMIT text box (Enter or clicking
/// elsewhere uses what's typed; empty for no limit), the WINDOW SIZE list of the
/// monitor's sizes, and BACK. While it's open the mouse works the menu and the
/// game reads no keys (input mode Widgets); BACK gives them back.
///
/// The keys are input actions in the mapping context "ScreenOptions"
/// ("OpenMenu", "NextRenderScale", "NextWindowSize"), except Alt+Enter.
/// The keys, while the menu is closed:
/// - Alt+Enter: a window or borderless full screen.
/// - F10: the next render scale in `scales` (1 is sharp, 0.4 the PS2's big pixels).
/// - F11: the next window size the monitor has, smaller than the monitor.
class ScreenOptions : public ps2::Actor {
public:
    /// Render scales F10 goes through, in order.
    std::string scales = "1 0.5 0.4 0.25";
    /// The key bound to the action that opens the menu.
    std::string menu_key = "Tab";
    /// The menu is open as play starts.
    bool start_open = false;

    static void fields(ps2::Fields<ScreenOptions>& f) {
        f.add("scales", &ScreenOptions::scales);
        f.add("menu_key", &ScreenOptions::menu_key);
        f.add("start_open", &ScreenOptions::start_open);
    }

    void on_begin() override;
    void on_tick(float dt) override;

private:
    /// The menu's panel, and its controls.
    ps2::Entity menu;
    ps2::Entity full_screen;
    ps2::Entity vsync;
    ps2::Entity render_scale;
    ps2::Entity fps_limit;
    bool open = false;

    void make_menu();
    /// A row of the menu: its name, then what's added to it.
    ps2::Entity add_row(ps2::Entity column, const std::string& label);
    ps2::Entity add_text(ps2::Entity parent, const std::string& text, float size = 16.0f);
    void open_menu();
    void close_menu();
    /// The controls show what's chosen now.
    void show_settings();
    void use_fps_limit(const std::string& typed);
    /// The window sizes the monitor has, smaller than it.
    std::vector<ps2::UVec2> window_sizes();
    void use_window_size(ps2::UVec2 size);
    void next_render_scale();
    void next_window_size();
};
