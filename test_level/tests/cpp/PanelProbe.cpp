// A class only for tests/classes.rs, not one of the Apartment's. Put on a Panel
// placed in the level, when it begins it fills the panel from code and puts a
// label over the picture of the placed camera named in `camera`, tagging itself
// with what the engine gave back:
// - "OnPanel" if the panel's root and its "Press" button came back;
// - "OnCamera" if the camera's root and its "Rec" text came back;
// - "PanelIsNoCamera" / "CameraIsNoPanel" if asking for the wrong one gave none;
// - each click of "Press" (the player's Hands press it with E) tags it
//   "Clicked<n>".
#include <string>

#include <ps2/actor.hpp>

class PanelProbe : public ps2::Actor {
public:
    static constexpr bool ticks = false;
    std::string camera;

    static void fields(ps2::Fields<PanelProbe>& f) { f.add("camera", &PanelProbe::camera); }

    void on_begin() override {
        ps2::Entity root = widgets.create_on_panel(self);
        ps2::Entity press = widgets.add(root, ps2::WidgetType::Button, "Press");
        widgets.set_anchor(press, ps2::Anchor::Stretch);
        ps2::Entity words = widgets.add(press, ps2::WidgetType::Text, "PressWords");
        widgets.set_text(words, "PRESS");
        if (root && press && words) tags.add(self, "OnPanel");
        widgets.on_clicked(press, [this] {
            clicks += 1;
            tags.add(self, "Clicked" + std::to_string(clicks));
        });

        ps2::Entity cam = world.find(camera);
        ps2::Entity over = widgets.create_on_camera(cam);
        ps2::Entity rec = widgets.add(over, ps2::WidgetType::Text, "Rec");
        widgets.set_text(rec, "REC");
        if (over && rec) tags.add(self, "OnCamera");
        if (!widgets.create_on_camera(self)) tags.add(self, "PanelIsNoCamera");
        if (!widgets.create_on_panel(cam)) tags.add(self, "CameraIsNoPanel");
    }

private:
    int clicks = 0;
};

extern "C" const Ps2Class* const* panel_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(PanelProbe)};
    *count = 1;
    return list;
}
