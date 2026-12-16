// A class only for tests/classes.rs, not one of the Apartment's: when it begins
// it gives itself a collision volume from code (a sphere of `radius` a metre
// above it, counting only objects tagged "Thing"), then tags what its volume
// tells it:
// - what comes in gets "Inside", what leaves loses it;
// - itself "Count<n>" with how many physics.overlapping() gives at each
//   on_overlap_begin, "Knows" if physics.is_overlapping(other) is true then,
//   "Left" at an on_overlap_end, "Empty" if overlapping_of(self) is empty then.
// When `closes_at` things are in it at once, it takes its volume away
// (physics.remove_volume), and everything in it leaves.
#include <string>

#include <nos/actor.hpp>

class Gatekeeper : public nos::Actor {
public:
    static constexpr bool ticks = false;
    float radius = 1.0f;
    int closes_at = 2;

    static void fields(nos::Fields<Gatekeeper>& f) {
        f.add("radius", &Gatekeeper::radius);
        f.add("closes_at", &Gatekeeper::closes_at);
    }

    void on_begin() override {
        nos::CollisionVolume volume = nos::CollisionVolume::sphere(radius).at({0.0f, 1.0f, 0.0f});
        volume.only_tag = "Thing";
        physics.set_volume(self, volume);
    }

    void on_overlap_begin(nos::Entity other) override {
        tags.add(other, "Inside");
        size_t count = physics.overlapping().size();
        tags.add(self, "Count" + std::to_string(count));
        if (physics.is_overlapping(other)) tags.add(self, "Knows");
        if (static_cast<int>(count) == closes_at) physics.remove_volume(self);
    }

    void on_overlap_end(nos::Entity other) override {
        tags.remove(other, "Inside");
        tags.add(self, "Left");
        if (physics.overlapping_of(self).empty()) tags.add(self, "Empty");
    }
};

extern "C" const NosClass* const* gatekeeper_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Gatekeeper)};
    *count = 1;
    return list;
}
