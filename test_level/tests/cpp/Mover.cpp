// A class only for tests/classes.rs, not one of the Apartment's: it walks to
// `x`, `z` and back, and tags itself with how each move ended ("Move1.Arrived",
// "Move2.Blocked"...), so the test sees on_move_done reach C++. It also sets the
// walking speed of the object named `other`.
#include <ps2/actor.hpp>

class Mover : public ps2::Character {
public:
    float x = 0.0f;
    float z = 0.0f;
    std::string other;

    static void fields(ps2::Fields<Mover>& f) {
        f.add("x", &Mover::x);
        f.add("z", &Mover::z);
        f.add("other", &Mover::other);
    }

    static constexpr bool ticks = false;

    void on_begin() override {
        movement.set_max_walk_speed(2.0f);
        if (movement.max_walk_speed() == 2.0f) tags.add(self, "Speed");
        ps2::Entity someone = world.find(other);
        if (movement.set_max_walk_speed_of(someone, 1.5f) && movement.max_walk_speed_of(someone) == 1.5f) {
            tags.add(self, "OtherSpeed");
        }
        start = transform.location();
        if (nav.move_to({x, 0.0f, z}, 0.2f) == ps2::MoveResult::Done) tags.add(self, "Going");
    }

    void on_move_done(ps2::MoveEnd how) override {
        ++moves;
        const char* name = how == ps2::MoveEnd::Arrived   ? "Arrived"
                           : how == ps2::MoveEnd::Blocked ? "Blocked"
                                                          : "Stopped";
        tags.add(self, "Move" + std::to_string(moves) + "." + name);
        // Back to where it started, once.
        if (moves == 1) nav.move_to(start, 0.2f);
    }

private:
    ps2::Vec3 start;
    int moves = 0;
};

extern "C" const Ps2Class* const* mover_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(Mover)};
    *count = 1;
    return list;
}
