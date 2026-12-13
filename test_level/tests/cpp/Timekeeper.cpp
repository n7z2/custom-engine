// A class only for tests/classes.rs, not one of the Apartment's: it sets timers
// when it begins and tags itself with what they did, so the test sees timers and
// physics.cast_ray work in C++:
// - "Cancelled" never (a timer cancelled at once), "CancelledAtOnce" if
//   is_active and remaining say it's gone, "EveryZeroRefused" if every(0) gives
//   no handle, "Waiting" if the repeating one is active with its time left;
// - "After" from a one-off timer after 0.2 s, which then casts a ray ahead (-Z)
//   from its own middle and tags what it hits "Traced" (not itself), and what's
//   behind that "TracedPast";
// - "Beat3" from a repeating one every 0.25 s, which cancels itself at its third
//   call; "TooMany" if it's called again after that.
#include <ps2/actor.hpp>

class Timekeeper : public ps2::Actor {
public:
    static constexpr bool ticks = false;

    void on_begin() override {
        ps2::TimerHandle never = timers.after(0.1f, [this] { tags.add(self, "Cancelled"); });
        timers.cancel(never);
        if (!timers.is_active(never) && !timers.remaining(never)) tags.add(self, "CancelledAtOnce");
        if (!timers.every(0.0f, [this] { tags.add(self, "Cancelled"); })) tags.add(self, "EveryZeroRefused");

        timers.after(0.2f, [this] { trace(); });
        beat = timers.every(0.25f, [this] {
            beats += 1;
            if (beats == 3) {
                timers.cancel(beat);
                tags.add(self, "Beat3");
            } else if (beats > 3) {
                tags.add(self, "TooMany");
            }
        });
        auto left = timers.remaining(beat);
        if (timers.is_active(beat) && left && *left > 0.2f) tags.add(self, "Waiting");
    }

private:
    ps2::TimerHandle beat;
    int beats = 0;

    void trace() {
        tags.add(self, "After");
        ps2::Vec3 from = transform.location();
        ps2::Vec3 to = from + ps2::Vec3(0.0f, 0.0f, -20.0f);
        auto first = physics.cast_ray(from, to);
        if (!first) return;
        tags.add(first->object, "Traced");
        if (auto past = physics.cast_ray(from, to, {first->object})) tags.add(past->object, "TracedPast");
    }
};

extern "C" const Ps2Class* const* timekeeper_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(Timekeeper)};
    *count = 1;
    return list;
}
