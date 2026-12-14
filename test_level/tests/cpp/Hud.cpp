// A class only for tests/classes.rs, not one of the Apartment's: when it begins
// it makes a widget over the player's view from code, element by element, and
// tags itself with what the engine gave back:
// - "Made" if every element came back, "TextHoldsNothing" if adding into a text
//   gave none, "Found" if widgets.find(root, "OkLabel") is the label;
// - each click of the "Ok" button tags it "Clicked<n>" and writes "Clicked <n>"
//   in the title; the second click removes the menu with the button in it;
// - the "Mute" button's function is taken off again with an empty one, so its
//   clicks tag nothing ("Muted" would say otherwise).
#include <string>

#include <ps2/actor.hpp>

class Hud : public ps2::Actor {
public:
    static constexpr bool ticks = false;

    void on_begin() override {
        root = widgets.create_on_screen(2);
        title = widgets.add(root, ps2::WidgetType::Text, "Title");
        widgets.set_text(title, "Hello");
        widgets.set_anchor(title, ps2::Anchor::Top);
        widgets.set_position(title, 0.0f, 20.0f);
        widgets.set_font(title, "", 24.0f);
        widgets.set_colour(title, {1.0f, 0.2f, 0.2f});
        widgets.set_shadow(title, 1.0f, 1.0f);

        menu = widgets.add(root, ps2::WidgetType::Column, "Menu");
        widgets.set_anchor(menu, ps2::Anchor::Centre);
        widgets.set_gap(menu, 0.0f, 6.0f);
        ps2::Entity ok = widgets.add(menu, ps2::WidgetType::Button, "Ok");
        widgets.set_padding(ok, 8.0f, 4.0f, 8.0f, 4.0f);
        widgets.set_alignment(ok, ps2::Align::Centre, ps2::Align::Start);
        ps2::Entity label = widgets.add(ok, ps2::WidgetType::Text, "OkLabel");
        widgets.set_text(label, "OK");
        ps2::Entity bar = widgets.add(menu, ps2::WidgetType::ProgressBar, "Bar");
        widgets.set_size(bar, 100.0f, 8.0f);
        widgets.set_progress(bar, 0.5f);
        ps2::Entity grid = widgets.add(menu, ps2::WidgetType::Grid, "Keys");
        widgets.set_columns(grid, 3);
        ps2::Entity dot = widgets.add(root, ps2::WidgetType::Image, "Dot");
        widgets.set_image(dot, "");
        widgets.set_visible(dot, false);

        if (title && menu && ok && label && bar && grid && dot) tags.add(self, "Made");
        if (!widgets.add(title, ps2::WidgetType::Text, "Inside")) tags.add(self, "TextHoldsNothing");
        if (widgets.find(root, "OkLabel") == label) tags.add(self, "Found");

        widgets.on_clicked(ok, [this] {
            clicks += 1;
            tags.add(self, "Clicked" + std::to_string(clicks));
            widgets.set_text(title, "Clicked " + std::to_string(clicks));
            if (clicks == 2) widgets.remove(menu);
        });

        ps2::Entity mute = widgets.add(root, ps2::WidgetType::Button, "Mute");
        widgets.on_clicked(mute, [this] { tags.add(self, "Muted"); });
        widgets.on_clicked(mute, {});
    }

private:
    ps2::Entity root;
    ps2::Entity title;
    ps2::Entity menu;
    int clicks = 0;
};

extern "C" const Ps2Class* const* hud_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(Hud)};
    *count = 1;
    return list;
}
