// A class only for tests/classes.rs, not one of the Apartment's: every frame it
// tags itself with what its senses tell it about itself and the object named
// `other`, so the test sees sight and rendering answer in C++: "SeesOther"
// (sight.has_line_to), "SeesFromAbove" (sight.has_line_from 10 m above it),
// "Drawn" (rendering.was_drawn), "OtherDrawn" (rendering.was_drawn_of).
#include <nos/actor.hpp>

class Watcher : public nos::Character {
public:
    std::string other;

    static void fields(nos::Fields<Watcher>& f) { f.add("other", &Watcher::other); }

    void on_tick(float) override {
        nos::Entity target = world.find(other);
        nos::Vec3 above = transform.location() + nos::Vec3{0.0f, 10.0f, 0.0f};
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

extern "C" const NosClass* const* watcher_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Watcher)};
    *count = 1;
    return list;
}
