// A class only for tests/classes.rs, not one of the Apartment's: physics
// forces from C++. Its fields name weightless balls of 30 kg and a statue that
// doesn't simulate physics. As it begins it:
// - tags itself "Simulates" if physics.is_simulating(kicked) (its body isn't
//   made yet), "StatueDoesnt" if not the statue, "StatueRefused" if pushing
//   the statue gives false;
// - kicks `kicked` with 60 N s (2 m/s), and `aside` with 30 N s toward -Z on
//   its +X side (1 m/s, and it spins);
// then from its 10th frame, for 60 frames (a second), pushes `pushed` with
// 30 N (to 1 m/s) and turns `spun` at 3 rad/s² (to 3 rad/s); and once
// `kicked` moves, sets `set` going up at 1 m/s and tags "VelocityRead" if
// physics.velocity gives that back.
#include <nos/actor.hpp>

class Pusher : public nos::Actor {
public:
    nos::Entity kicked;
    nos::Entity aside;
    nos::Entity pushed;
    nos::Entity spun;
    nos::Entity set;
    nos::Entity statue;

    static void fields(nos::Fields<Pusher>& f) {
        f.add("kicked", &Pusher::kicked);
        f.add("aside", &Pusher::aside);
        f.add("pushed", &Pusher::pushed);
        f.add("spun", &Pusher::spun);
        f.add("set", &Pusher::set);
        f.add("statue", &Pusher::statue);
    }

    void on_begin() override {
        if (physics.is_simulating(kicked)) tags.add(self, "Simulates");
        if (!physics.is_simulating(statue)) tags.add(self, "StatueDoesnt");
        if (!physics.add_impulse(statue, nos::Vec3(1.0f, 0.0f, 0.0f)) && !physics.add_force(statue, nos::Vec3::unit_x()) &&
            !physics.set_velocity(statue, nos::Vec3::unit_x())) {
            tags.add(self, "StatueRefused");
        }
        physics.add_impulse(kicked, nos::Vec3(60.0f, 0.0f, 0.0f));
        if (std::optional<nos::Vec3> at = transform.location_of(aside)) {
            physics.add_impulse_at(aside, nos::Vec3(0.0f, 0.0f, -30.0f), *at + nos::Vec3(0.25f, 0.0f, 0.0f));
        }
    }

    void on_tick(float) override {
        ++frames;
        if (frames >= 10 && frames < 70) {
            physics.add_force(pushed, nos::Vec3(30.0f, 0.0f, 0.0f));
            physics.add_torque(spun, nos::Vec3(0.0f, 3.0f, 0.0f), true);
        }
        if (!was_set && physics.velocity(kicked) != nos::Vec3::zero()) {
            was_set = true;
            physics.set_velocity(set, nos::Vec3::unit_y());
            if (physics.velocity(set) == nos::Vec3::unit_y()) tags.add(self, "VelocityRead");
        }
    }

private:
    int frames = 0;
    bool was_set = false;
};

extern "C" const NosClass* const* pusher_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Pusher)};
    *count = 1;
    return list;
}
