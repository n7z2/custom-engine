// A class only for tests/classes.rs, not one of the Apartment's: its events nest.
// The `first` one removes `other` in on_tick; the other's on_end removes the
// first, whose on_end then runs inside its own on_tick. Afterwards its groups
// must still work: it tags itself "StillLinked".
#include <ps2/actor.hpp>

class Nesting : public ps2::Actor {
public:
    std::string other;
    bool first = false;

    static void fields(ps2::Fields<Nesting>& f) {
        f.add("other", &Nesting::other);
        f.add("first", &Nesting::first);
    }

    void on_tick(float) override {
        // Not in the first frame: the other may not have begun yet.
        if (!first || done || ++tick_count < 3) return;
        done = true;
        world.despawn(world.find(other));
        tags.add(self, "StillLinked");
    }

    void on_end() override {
        if (!first) world.despawn(world.find(other));
    }

private:
    bool done = false;
    int tick_count = 0;
};

extern "C" const Ps2Class* const* nesting_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(Nesting)};
    *count = 1;
    return list;
}
