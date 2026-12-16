// A class only for tests/classes.rs, not one of the Apartment's: it starts
// routines when it begins and tags itself with what their steps did, so the test
// sees routines work in C++:
// - "Dark" at once, "Scream" 0.3 s later, then waits until it's tagged "Open"
//   (by the test) and tags itself "Opened", then waits for the event "go" and
//   tags itself "Bow", and "ThrowEnded" if the routine whose step threw is over;
// - "CancelledAtOnce" if a routine cancelled at once isn't active ("Cancelled"
//   never), "EmptyRefused" if a routine without steps gives no handle;
// - "AfterThrow" never: a step that throws ends its routine;
// - "Late" never: a routine waiting 5 s, stopped by routines.cancel_all when
//   the test tags it "Quiet".
// - "ZeroNextFrame" if a routine's wait(0) and timers.after(0) both run the
//   next frame, the timer first;
// - "Encore" once a routine started from on_event("again"), waiting for
//   "again", hears the next one (not the one that started it).
// It sends itself "go" when the test tags it "Go", and "again" when tagged
// "Again" (taking the tag off).
#include <nos/actor.hpp>

class Stagehand : public nos::Actor {
public:
    void on_begin() override {
        show = routines.start(nos::Routine()
                                  .then([this] { tags.add(self, "Dark"); })
                                  .wait(0.3f)
                                  .then([this] { tags.add(self, "Scream"); })
                                  .wait_until([this] { return tags.has(self, "Open"); })
                                  .then([this] { tags.add(self, "Opened"); })
                                  .wait_for_event("go")
                                  .then([this] {
                                      if (routines.is_active(show)) tags.add(self, "Bow");
                                      if (!routines.is_active(thrower)) tags.add(self, "ThrowEnded");
                                  }));

        nos::RoutineHandle never = routines.start(nos::Routine().then([this] { tags.add(self, "Cancelled"); }));
        routines.cancel(never);
        if (!routines.is_active(never)) tags.add(self, "CancelledAtOnce");
        if (!routines.start(nos::Routine())) tags.add(self, "EmptyRefused");

        thrower = routines.start(nos::Routine()
                                     .wait(0.1f)
                                     .then([] { throw std::runtime_error("a step that throws, on purpose"); })
                                     .then([this] { tags.add(self, "AfterThrow"); }));
        routines.start(nos::Routine().wait(5.0f).then([this] { tags.add(self, "Late"); }));

        begun = world.time_seconds();
        timers.after(0.0f, [this] { timer_at = world.time_seconds(); });
        routines.start(nos::Routine().wait(0.0f).then([this] {
            if (timer_at > begun && timer_at == world.time_seconds()) tags.add(self, "ZeroNextFrame");
        }));
    }

    void on_event(const std::string& name, nos::Entity) override {
        if (name == "again" && !waiting_again) {
            waiting_again = true;
            routines.start(nos::Routine().wait_for_event("again").then([this] { tags.add(self, "Encore"); }));
        }
    }

    void on_tick(float) override {
        if (tags.has(self, "Go")) {
            tags.remove(self, "Go");
            events.send(self, "go");
        }
        if (tags.has(self, "Again")) {
            tags.remove(self, "Again");
            events.send(self, "again");
        }
        if (tags.has(self, "Quiet")) routines.cancel_all();
    }

private:
    nos::RoutineHandle show;
    nos::RoutineHandle thrower;
    bool waiting_again = false;
    float begun = 0.0f;
    float timer_at = -1.0f;
};

extern "C" const NosClass* const* stagehand_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Stagehand)};
    *count = 1;
    return list;
}
