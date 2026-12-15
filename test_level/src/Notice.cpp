#include "Notice.h"

void Notice::on_begin() {
    const ps2::Colour red{0.55f, 0.05f, 0.05f};
    ps2::Entity root = widgets.create_on_panel(self);
    if (!root) {
        log.warning("Notice: put it on a Panel");
        return;
    }
    // The paper, filling the panel.
    ps2::Entity paper = widgets.add(root, ps2::WidgetType::Box, "Paper");
    widgets.set_anchor(paper, ps2::Anchor::Stretch);
    widgets.set_padding(paper, 10.0f, 12.0f, 10.0f, 10.0f);
    widgets.set_colour(paper, {0.86f, 0.83f, 0.72f});
    widgets.set_edge(paper, 2.0f, {0.55f, 0.5f, 0.4f});
    ps2::Entity column = widgets.add(paper, ps2::WidgetType::Column, "Lines");
    widgets.set_alignment(column, ps2::Align::Fill, ps2::Align::Fill);
    widgets.set_gap(column, 0.0f, 8.0f);

    ps2::Entity heading = widgets.add(column, ps2::WidgetType::Text, "Title");
    widgets.set_alignment(heading, ps2::Align::Centre, ps2::Align::Start);
    widgets.set_font(heading, "", 26.0f);
    widgets.set_colour(heading, red);
    widgets.set_text(heading, title);
    ps2::Entity rule = widgets.add(column, ps2::WidgetType::Box, "Rule");
    widgets.set_alignment(rule, ps2::Align::Fill, ps2::Align::Start);
    widgets.set_size(rule, 0.0f, 2.0f);
    widgets.set_colour(rule, red);

    // Its lines, one under the other.
    std::string text;
    for (size_t i = 0; i < lines.size(); ++i) text += (i ? "\n" : "") + lines[i];
    ps2::Entity body = widgets.add(column, ps2::WidgetType::Text, "Body");
    widgets.set_font(body, "", 13.0f);
    widgets.set_colour(body, {0.1f, 0.1f, 0.12f});
    widgets.set_text(body, text);
    // The rest of the room, so the signature is at the bottom.
    ps2::Entity space = widgets.add(column, ps2::WidgetType::Spacer, "Space");
    widgets.set_alignment(space, ps2::Align::Start, ps2::Align::Fill);
    ps2::Entity signature = widgets.add(column, ps2::WidgetType::Text, "Signed");
    widgets.set_alignment(signature, ps2::Align::End, ps2::Align::Start);
    widgets.set_font(signature, "", 11.0f);
    widgets.set_colour(signature, {0.25f, 0.25f, 0.3f});
    widgets.set_text(signature, signed_by);
}
