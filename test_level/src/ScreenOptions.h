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
/// Beside it, CONTROLS: the actions in `controls` with the keys bound to them
/// now (`input.keys_for_action`). Click one and press a key: it's bound instead
/// (`input.unbind_key`, `input.bind_key`, with the value the old key gave:
/// `input.binding_value`), read with `input.keys_just_pressed`, which a menu
/// gets in the Widgets mode while the game reads no keys; so the key pressed
/// doesn't also do its action. Escape cancels, and so does a click on the menu
/// (`widgets.is_hovered`), which then does what it does (BACK, another line, or
/// the waiting line again); a mouse button is chosen by clicking outside the
/// menu. (In the editor's Play, Esc stops Play, as in Unreal: click to cancel.)
/// The keys aren't saved between runs yet (no general saved-settings block for
/// them in the engine): each run starts with the classes' own key fields.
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
    /// What CONTROLS lists, separated by commas: the name shown, the mapping
    /// context and the action, and, for one key of an action whose keys give
    /// different values ("Move"), the value it gives ("0 1 0"; else 1 0 0).
    std::string controls =
        "FORWARD:Player:Move:0 1 0, BACK:Player:Move:0 -1 0, LEFT:Player:Move:-1 0 0, "
        "RIGHT:Player:Move:1 0 0, RUN:Player:Run, JUMP:Player:Jump, VIEW:Player:SwitchView, "
        "USE:Hands:Use, FLASHLIGHT:Flashlight:Flashlight, OPTIONS:ScreenOptions:OpenMenu";
    /// With `start_open`: the CONTROLS line (its name shown, "JUMP") waiting for
    /// a key as play starts; empty for none.
    std::string start_rebinding;

    static void fields(ps2::Fields<ScreenOptions>& f) {
        f.add("scales", &ScreenOptions::scales).tooltip("Render scales F10 goes through, in order.");
        f.add("menu_key", &ScreenOptions::menu_key).tooltip("The key bound to the action that opens the menu.");
        f.add("start_open", &ScreenOptions::start_open).tooltip("The menu is open as play starts.");
        f.add("controls", &ScreenOptions::controls).tooltip("What CONTROLS lists: NAME:context:action[:value], separated by commas.");
        f.add("start_rebinding", &ScreenOptions::start_rebinding)
            .tooltip("The CONTROLS line (its name shown) waiting for a key as play starts; empty for none.")
            .edit_condition("start_open")
            .edit_condition_hides();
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

    /// A line of CONTROLS: an action's key (or the one of its keys that gives
    /// `value`), and the text on its button.
    struct Control {
        std::string name;
        std::string context;
        std::string action;
        ps2::Vec3 value;
        ps2::Entity button;
        ps2::Entity key_text;
        /// What its text says now.
        std::string shown;
    };
    ps2::Entity controls_panel;
    std::vector<Control> control_list;
    /// The line waiting for a key, or -1.
    int listening = -1;
    /// The line whose wait a click on the menu ended, until its button's click
    /// comes (so clicking the waiting line again cancels), or -1.
    int cancelled_by_click = -1;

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
    /// CONTROLS, from `controls`.
    void make_controls(ps2::Entity panels);
    /// The keys of a line, bound now.
    std::vector<std::string> keys_of(const Control& control);
    /// Each line shows its keys, or that it waits for one (its text set only
    /// when that changes).
    void show_keys();
    /// Waits for a key for line `index`.
    void listen(int index);
    /// The key pressed while waiting: bound to the line's action, or Escape cancels.
    void use_pressed_key();
};
