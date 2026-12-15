// A class only for tests/classes.rs, not one of the Apartment's: fields that are
// other objects of the level (Unreal's TObjectPtr<AActor>), one only taking a
// Door, and an array of them. As it begins it tags itself with what it was
// given: "Target=<name>", "Door=<name>" and "Other<n>=<name>" for each of others,
// the name being "Lamp", "Door" or "Probe" (found with world.find), "other" for
// another object, or "none".
#include <ps2/actor.hpp>

class ObjectProbe : public ps2::Actor {
public:
    static constexpr bool ticks = false;
    ps2::Entity target;
    ps2::Entity door;
    std::vector<ps2::Entity> others;

    static void fields(ps2::Fields<ObjectProbe>& f) {
        f.add("target", &ObjectProbe::target);
        f.add("door", &ObjectProbe::door, "Door");
        f.add("others", &ObjectProbe::others);
    }

    void on_begin() override {
        tags.add(self, "Target=" + name_of(target));
        tags.add(self, "Door=" + name_of(door));
        for (size_t n = 0; n < others.size(); ++n) tags.add(self, "Other" + std::to_string(n) + "=" + name_of(others[n]));
    }

private:
    std::string name_of(ps2::Entity object) {
        if (!object) return "none";
        for (const char* name : {"Lamp", "Door", "Probe"}) {
            if (object == world.find(name)) return name;
        }
        return "other";
    }
};

extern "C" const Ps2Class* const* object_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(ObjectProbe)};
    *count = 1;
    return list;
}
