#pragma once
#include <ps2/actor.hpp>

/// The Apartment's screen options, on keys until it has an options menu: each
/// change is applied and saved for the player (engine: `settings`).
/// - Alt+Enter: a window or borderless full screen.
/// - F10: the next render scale in `scales` (1 is sharp, 0.4 the PS2's big pixels).
/// - F11: the next window size the monitor has, smaller than the monitor.
class ScreenOptions : public ps2::Actor {
public:
    /// Render scales F10 goes through, in order.
    std::string scales = "1 0.5 0.4 0.25";

    static void fields(ps2::Fields<ScreenOptions>& f) { f.add("scales", &ScreenOptions::scales); }

    void on_tick(float dt) override;

private:
    void next_render_scale();
    void next_window_size();
};
