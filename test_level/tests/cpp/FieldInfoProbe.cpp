// A class only for tests/classes.rs, not one of the Apartment's: fields that say
// more about themselves for Details, as Unreal's UPROPERTY meta (ToolTip, Units,
// ClampMin / ClampMax, EditCondition / EditConditionHides, an asset kind).
#include <cstddef>

#include <ps2/actor.hpp>

class FieldInfoProbe : public ps2::Actor {
public:
    static constexpr bool ticks = false;
    bool lit = false;
    float range = 5.0f;
    int steps = 2;
    std::string hum_sound;
    std::vector<std::string> pictures;
    std::vector<float> delays;
    std::string note;

    static void fields(ps2::Fields<FieldInfoProbe>& f) {
        f.add("lit", &FieldInfoProbe::lit).tooltip("On as play starts.");
        f.add("range", &FieldInfoProbe::range)
            .tooltip("How far it lights.")
            .units(ps2::Unit::Metres)
            .clamp_min(0)
            .clamp_max(20)
            .edit_condition("lit");
        f.add("steps", &FieldInfoProbe::steps).edit_condition("!lit").edit_condition_hides();
        f.add("hum_sound", &FieldInfoProbe::hum_sound).asset(ps2::AssetKind::Sound);
        f.add("pictures", &FieldInfoProbe::pictures).asset(ps2::AssetKind::Texture);
        f.add("delays", &FieldInfoProbe::delays).units(ps2::Unit::Seconds).clamp_min(0.1);
        f.add("note", &FieldInfoProbe::note);
    }
};

extern "C" const Ps2Class* const* field_info_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(FieldInfoProbe)};
    *count = 1;
    return list;
}

// Ps2Field as the C++ compiler lays it out: its size, then where each member
// starts, for the test to compare with the engine's #[repr(C)] struct.
extern "C" uint32_t field_info_probe_layout(uint32_t* out) {
    const uint32_t layout[] = {
        sizeof(Ps2Field),
        offsetof(Ps2Field, name),
        offsetof(Ps2Field, kind),
        offsetof(Ps2Field, object_class),
        offsetof(Ps2Field, tooltip),
        offsetof(Ps2Field, units),
        offsetof(Ps2Field, asset),
        offsetof(Ps2Field, flags),
        offsetof(Ps2Field, clamp_min),
        offsetof(Ps2Field, clamp_max),
        offsetof(Ps2Field, edit_condition),
        offsetof(Ps2Field, display_name),
    };
    const uint32_t count = sizeof(layout) / sizeof(layout[0]);
    for (uint32_t n = 0; n < count; ++n) out[n] = layout[n];
    return count;
}
