// A class only for tests/classes.rs, not one of the Apartment's: every frame it
// tags itself with what its senses tell it about itself and the object named
// `other`, so the test sees sight and rendering answer in C++: "SeesOther"
// (sight.has_line_to), "SeesFromAbove" (sight.has_line_from 10 m above it),
// "Drawn" (rendering.was_drawn), "OtherDrawn" (rendering.was_drawn_of).
#include <ps2/actor.hpp>

class Watcher : public ps2::Character {
public:
    std::string other;

    static void fields(ps2::Fields<Watcher>& f) { f.add("other", &Watcher::other); }

    void on_tick(float) override {
        ps2::Entity target = world.find(other);
        ps2::Vec3 above = transform.location() + ps2::Vec3{0.0f, 10.0f, 0.0f};
        mark("SeesOther", sight.has_line_to(target));
        mark("SeesFromAbove", sight.has_line_from(above, target));
        mark("Drawn", rendering.was_drawn());
        mark("OtherDrawn", rendering.was_drawn_of(target, 0.2f));
    }

private:
    void mark(const char* tag, bool on) {
        if (on) tags.add(self, tag);
        else tags.remove(self, tag);
    }
};

extern "C" const Ps2Class* const* watcher_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(Watcher)};
    *count = 1;
    return list;
}
