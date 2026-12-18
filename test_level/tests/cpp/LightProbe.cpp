// A class only for tests/classes.rs, not one of the Apartment's: the light
// functions the Apartment's Flashlight doesn't read back itself, from C++. As it
// begins it gives its own object a spot light, sets it and tags itself with
// what read back right: "Added", "Settings", "Hidden", "OneLight"; and with
// "NotALight" if the setters refuse an object that isn't one (`other`, by name);
// "Warmth" if its Warmth and Colour from warmth read back; "Tube" if a placed
// point light (`lamp`, by name) takes a tube length and the spot refuses one;
// "Looks" if Fade curve, Shine and Bounce (the placed one's only) read back.
#include <nos/actor.hpp>

class LightProbe : public nos::Actor {
public:
    static constexpr bool ticks = false;
    std::string other;
    std::string lamp;

    static void fields(nos::Fields<LightProbe>& f) {
        f.add("other", &LightProbe::other);
        f.add("lamp", &LightProbe::lamp);
    }

    void on_begin() override {
        if (light.add_spot_light(self) && light.is_visible(self) && light.intensity(self) == 1.8f) {
            tags.add(self, "Added");
        }
        if (!light.add_spot_light(self)) tags.add(self, "OneLight");
        light.set_intensity(self, 0.5f);
        light.set_colour(self, nos::Colour(0.25f, 0.5f, 1.0f));
        light.set_range(self, 3.0f);
        light.set_cone_angle(self, 40.0f);
        if (light.intensity(self) == 0.5f && light.colour(self) == nos::Colour(0.25f, 0.5f, 1.0f) &&
            light.range(self) == 3.0f && light.cone_angle(self) == 40.0f) {
            tags.add(self, "Settings");
        }
        light.set_visible(self, false);
        if (!light.is_visible(self)) tags.add(self, "Hidden");
        nos::Entity thing = world.find(other.c_str());
        if (thing && !light.set_intensity(thing, 1.0f) && light.colour(thing).a == 0.0f) tags.add(self, "NotALight");
        if (light.warmth(self) == 6500.0f && !light.colour_from_warmth(self) && light.set_warmth(self, 2700.0f) &&
            light.set_colour_from_warmth(self, true) && light.warmth(self) == 2700.0f && light.colour_from_warmth(self) &&
            !light.set_warmth(thing, 2700.0f) && light.warmth(thing) == 0.0f) {
            tags.add(self, "Warmth");
        }
        nos::Entity bulb = world.find(lamp.c_str());
        if (bulb && light.set_tube_length(bulb, 1.25f) && light.tube_length(bulb) == 1.25f &&
            !light.set_tube_length(self, 1.0f) && light.tube_length(self) == 0.0f) {
            tags.add(self, "Tube");
        }
        if (light.fade_curve(self) == 2.0f && light.set_fade_curve(self, 8.0f) && light.fade_curve(self) == 8.0f &&
            light.shine(self) == 1.0f && light.set_shine(self, 0.0f) && light.shine(self) == 0.0f &&
            !light.set_bounce(self, 3.0f) && light.bounce(self) == 0.0f && bulb && light.bounce(bulb) == 1.0f &&
            light.set_bounce(bulb, 3.0f) && light.bounce(bulb) == 3.0f && !light.set_fade_curve(thing, 1.0f) &&
            light.fade_curve(thing) == 0.0f && !light.set_shine(thing, 1.0f) && light.shine(thing) == 0.0f &&
            !light.set_bounce(thing, 1.0f) && light.bounce(thing) == 0.0f) {
            tags.add(self, "Looks");
        }
    }
};

extern "C" const NosClass* const* light_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(LightProbe)};
    *count = 1;
    return list;
}
