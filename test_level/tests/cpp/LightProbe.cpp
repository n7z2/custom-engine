// A class only for tests/classes.rs, not one of the Apartment's: the light
// functions the Apartment's Flashlight doesn't read back itself, from C++. As it
// begins it gives its own object a spot light, sets it and tags itself with
// what read back right: "Added", "Settings", "Hidden", "OneLight"; and with
// "NotALight" if the setters refuse an object that isn't one (`other`, by name).
#include <ps2/actor.hpp>

class LightProbe : public ps2::Actor {
public:
    static constexpr bool ticks = false;
    std::string other;

    static void fields(ps2::Fields<LightProbe>& f) { f.add("other", &LightProbe::other); }

    void on_begin() override {
        if (light.add_spot_light(self) && light.is_visible(self) && light.intensity(self) == 1.8f) {
            tags.add(self, "Added");
        }
        if (!light.add_spot_light(self)) tags.add(self, "OneLight");
        light.set_intensity(self, 0.5f);
        light.set_colour(self, ps2::Colour(0.25f, 0.5f, 1.0f));
        light.set_range(self, 3.0f);
        light.set_cone_angle(self, 40.0f);
        if (light.intensity(self) == 0.5f && light.colour(self) == ps2::Colour(0.25f, 0.5f, 1.0f) &&
            light.range(self) == 3.0f && light.cone_angle(self) == 40.0f) {
            tags.add(self, "Settings");
        }
        light.set_visible(self, false);
        if (!light.is_visible(self)) tags.add(self, "Hidden");
        ps2::Entity thing = world.find(other.c_str());
        if (thing && !light.set_intensity(thing, 1.0f) && light.colour(thing).a == 0.0f) tags.add(self, "NotALight");
    }
};

extern "C" const Ps2Class* const* light_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(LightProbe)};
    *count = 1;
    return list;
}
