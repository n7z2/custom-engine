// A class only for tests/classes.rs, not one of the Apartment's: it walks to
// `x`, `z` and back, and tags itself with how each move ended ("Move1.Arrived",
// "Move2.Blocked"...), so the test sees on_move_done reach C++. It also sets the
// walking speed of the object named `other`.
#include <nos/actor.hpp>

class Mover : public nos::Character {
public:
    float x = 0.0f;
    float z = 0.0f;
    std::string other;

    static void fields(nos::Fields<Mover>& f) {
        f.add("x", &Mover::x);
        f.add("z", &Mover::z);
        f.add("other", &Mover::other);
    }

    static constexpr bool ticks = false;

    void on_begin() override {
        movement.set_max_walk_speed(2.0f);
        if (movement.max_walk_speed() == 2.0f) tags.add(self, "Speed");
        nos::Entity someone = world.find(other);
        if (movement.set_max_walk_speed_of(someone, 1.5f) && movement.max_walk_speed_of(someone) == 1.5f) {
            tags.add(self, "OtherSpeed");
        }
        start = transform.location();
        if (nav.move_to({x, 0.0f, z}, 0.2f) == nos::MoveResult::Done) tags.add(self, "Going");
    }

    void on_move_done(nos::MoveEnd how) override {
        ++moves;
        const char* name = how == nos::MoveEnd::Arrived   ? "Arrived"
                           : how == nos::MoveEnd::Blocked ? "Blocked"
                                                          : "Stopped";
        tags.add(self, "Move" + std::to_string(moves) + "." + name);
        // Back to where it started, once.
        if (moves == 1) nav.move_to(start, 0.2f);
    }

private:
    nos::Vec3 start;
    int moves = 0;
};

extern "C" const NosClass* const* mover_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Mover)};
    *count = 1;
    return list;
}
