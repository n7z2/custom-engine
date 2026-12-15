#pragma once
#include <ps2/actor.hpp>

/// Over the picture of the Security Camera it's on (its actor class): a red
/// warning, `text`, blinking at the bottom right, clear of the VHS label and
/// clock. It shows on every TV tuned to the camera. Sizes are in pixels of a
/// 480-line picture.
class CctvOverlay : public ps2::Actor {
public:
    /// The warning shown.
    std::string text = "MOTION";
    /// From one blink to the next.
    float blink_every = 0.8f;

    static void fields(ps2::Fields<CctvOverlay>& f) {
        f.add("text", &CctvOverlay::text);
        f.add("blink_every", &CctvOverlay::blink_every).units(ps2::Unit::Seconds).clamp_min(0.05);
    }

    void on_begin() override;
};
