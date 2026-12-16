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

#include <nos/actor.hpp>

class PanelProbe : public nos::Actor {
public:
    static constexpr bool ticks = false;
    std::string camera;

    static void fields(nos::Fields<PanelProbe>& f) { f.add("camera", &PanelProbe::camera); }

    void on_begin() override {
        nos::Entity root = widgets.create_on_panel(self);
        nos::Entity press = widgets.add(root, nos::WidgetType::Button, "Press");
        widgets.set_anchor(press, nos::Anchor::Stretch);
        nos::Entity words = widgets.add(press, nos::WidgetType::Text, "PressWords");
        widgets.set_text(words, "PRESS");
        if (root && press && words) tags.add(self, "OnPanel");
        widgets.on_clicked(press, [this] {
            clicks += 1;
            tags.add(self, "Clicked" + std::to_string(clicks));
        });

        nos::Entity cam = world.find(camera);
        nos::Entity over = widgets.create_on_camera(cam);
        nos::Entity rec = widgets.add(over, nos::WidgetType::Text, "Rec");
        widgets.set_text(rec, "REC");
        if (over && rec) tags.add(self, "OnCamera");
        if (!widgets.create_on_camera(self)) tags.add(self, "PanelIsNoCamera");
        if (!widgets.create_on_panel(cam)) tags.add(self, "CameraIsNoPanel");
    }

private:
    int clicks = 0;
};

extern "C" const NosClass* const* panel_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(PanelProbe)};
    *count = 1;
    return list;
}
