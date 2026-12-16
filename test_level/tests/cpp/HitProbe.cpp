// A class only for tests/classes.rs, not one of the Apartment's: hits from
// C++. On a ball dropped onto the floor and on the floor, each naming the other
// in `expected`. Each on_hit tags it: "Hit" the first time, "HitAgain" after;
// "Expected" if `other` is `expected`; "Up" or "Down", the way it was pushed;
// "AtGround" if they touched at the floor's height (0); "Hard" if the impulse
// is from `min_impulse` to `max_impulse` newton-seconds.
#include <cmath>

#include <nos/actor.hpp>

class HitProbe : public nos::Actor {
public:
    static constexpr bool ticks = false;

    nos::Entity expected;
    float min_impulse = 0.0f;
    float max_impulse = 0.0f;

    static void fields(nos::Fields<HitProbe>& f) {
        f.add("expected", &HitProbe::expected);
        f.add("min_impulse", &HitProbe::min_impulse);
        f.add("max_impulse", &HitProbe::max_impulse);
    }

    void on_hit(nos::Entity other, nos::Vec3 point, nos::Vec3 normal, float impulse) override {
        tags.add(self, hits++ == 0 ? "Hit" : "HitAgain");
        if (other == expected) tags.add(self, "Expected");
        if (normal.y > 0.99f) tags.add(self, "Up");
        if (normal.y < -0.99f) tags.add(self, "Down");
        if (std::fabs(point.y) < 0.05f) tags.add(self, "AtGround");
        if (impulse >= min_impulse && impulse <= max_impulse) tags.add(self, "Hard");
    }

private:
    int hits = 0;
};

extern "C" const NosClass* const* hit_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(HitProbe)};
    *count = 1;
    return list;
}
