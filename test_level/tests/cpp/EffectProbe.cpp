// A class only for tests/classes.rs, not one of the Apartment's: a screen
// effect's vector and colour settings from C++, on the Camera it's on. As it
// begins it puts `shader` on its camera and tags itself with what worked:
// "Set" (a colour set), "ReadBack" (read back as set), "Unset" (one not set
// reads 0 while the shader isn't loaded), "NotOn" (refused for a shader not on).
#include <ps2/actor.hpp>

class EffectProbe : public ps2::Actor {
public:
    static constexpr bool ticks = false;
    std::string shader;

    static void fields(ps2::Fields<EffectProbe>& f) { f.add("shader", &EffectProbe::shader); }

    void on_begin() override {
        if (!screen.add_effect(self, shader)) {
            return;
        }
        if (screen.set_effect_vector(self, shader, "edge_colour", {0.1f, 0.2f, 0.9f})) tags.add(self, "Set");
        if (screen.effect_vector(self, shader, "edge_colour") == ps2::Vec4(0.1f, 0.2f, 0.9f, 0.0f)) tags.add(self, "ReadBack");
        if (screen.effect_vector(self, shader, "centre") == ps2::Vec4()) tags.add(self, "Unset");
        if (!screen.set_effect_vector(self, "Shaders/Other.wgsl", "edge_colour", {1.0f, 0.0f})) tags.add(self, "NotOn");
    }
};

extern "C" const Ps2Class* const* effect_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(EffectProbe)};
    *count = 1;
    return list;
}
