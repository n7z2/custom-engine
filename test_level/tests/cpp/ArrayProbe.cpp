// A class only for tests/classes.rs, not one of the Apartment's: fields that are
// arrays (std::vector, Unreal's TArray), some empty by default. As it begins it
// tags itself with what it was given: "Delays.<n>" for how many delays and their
// sum in tenths, "Code.<n>" for each code, "On" / "Off" for each switch, and
// "Name=<name>" for each name (an empty one as "Name=").
#include <nos/actor.hpp>

class ArrayProbe : public nos::Actor {
public:
    static constexpr bool ticks = false;
    std::vector<float> delays = {0.1f, 2.5f};
    std::vector<int> codes;
    std::vector<bool> switches = {true};
    std::vector<std::string> names;

    static void fields(nos::Fields<ArrayProbe>& f) {
        f.add("delays", &ArrayProbe::delays);
        f.add("codes", &ArrayProbe::codes);
        f.add("switches", &ArrayProbe::switches);
        f.add("names", &ArrayProbe::names);
    }

    void on_begin() override {
        float sum = 0.0f;
        for (float d : delays) sum += d;
        tags.add(self, "Delays." + std::to_string(delays.size()) + "." + std::to_string(std::lround(sum * 10.0f)));
        for (int c : codes) tags.add(self, "Code." + std::to_string(c));
        for (bool on : switches) tags.add(self, on ? "On" : "Off");
        for (const std::string& name : names) tags.add(self, "Name=" + name);
    }
};

extern "C" const NosClass* const* array_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(ArrayProbe)};
    *count = 1;
    return list;
}
