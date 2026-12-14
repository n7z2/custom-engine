#include "CctvOverlay.h"

void CctvOverlay::on_begin() {
    ps2::Entity root = widgets.create_on_camera(self);
    if (!root) {
        log.warning("CctvOverlay: put it on a Security Camera");
        return;
    }
    ps2::Entity warning = widgets.add(root, ps2::WidgetType::Box, "Warning");
    widgets.set_anchor(warning, ps2::Anchor::BottomRight);
    widgets.set_position(warning, -14.4f, -14.4f);
    widgets.set_padding(warning, 7.2f, 2.4f, 7.2f, 2.4f);
    widgets.set_colour(warning, {0.6f, 0.0f, 0.0f, 0.85f});
    widgets.set_corners(warning, 2.4f);
    ps2::Entity words = widgets.add(warning, ps2::WidgetType::Text, "WarningText");
    widgets.set_font(words, "", 28.8f);
    widgets.set_colour(words, {1.0f, 0.95f, 0.9f});
    widgets.set_text(words, text);
    widgets.play_blink(warning, blink_every, 0.6f);
}
