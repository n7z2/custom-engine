// Classes only for tests/classes.rs, not the Apartment's: the pause from C++.
// PauseProbe, which ticks while the game is paused, pauses it at its 10th tick
// and lets it go on 30 ticks later, and tags itself:
// - "StartsUnpaused"; "Paused" if is_paused says so at once, "GoesOn" the same
//   once it's let go on;
// - "TimeStands" if time_seconds didn't move on over those ticks, while
//   delta_seconds was what on_tick got, above 0 ("TimeMoved", "NoSeconds" else).
// Bystander, a class like most, tags itself "TickedWhilePaused" if it ever is.
#include <nos/actor.hpp>

class PauseProbe : public nos::Actor {
public:
    static constexpr bool ticks_when_paused = true;

    void on_begin() override {
        if (!world.is_paused()) tags.add(self, "StartsUnpaused");
    }

    void on_tick(float dt) override {
        count += 1;
        if (count == 10) {
            world.set_paused(true);
            if (world.is_paused()) tags.add(self, "Paused");
            at = world.time_seconds();
        } else if (count > 10 && count <= 40) {
            if (world.time_seconds() != at) tags.add(self, "TimeMoved");
            if (dt <= 0.0f || dt != world.delta_seconds()) tags.add(self, "NoSeconds");
        }
        if (count == 40) {
            if (world.time_seconds() == at) tags.add(self, "TimeStands");
            world.set_paused(false);
            if (!world.is_paused()) tags.add(self, "GoesOn");
        }
    }

private:
    int count = 0;
    float at = 0.0f;
};

class Bystander : public nos::Actor {
public:
    void on_tick(float dt) override {
        // The frame a pause is asked for is still the game's.
        paused_frames = world.is_paused() ? paused_frames + 1 : 0;
        // An app's very first frame has no seconds yet.
        if (paused_frames > 1 || (ticked && dt <= 0.0f)) tags.add(self, "TickedWhilePaused");
        tags.add(self, "Ticks");
        ticked = true;
    }

private:
    int paused_frames = 0;
    bool ticked = false;
};

extern "C" const NosClass* const* pause_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(PauseProbe), NOS_CLASS(Bystander)};
    *count = 2;
    return list;
}
