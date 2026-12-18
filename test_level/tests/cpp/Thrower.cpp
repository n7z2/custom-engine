// A test-only class whose constructor throws: the engine leaves it out, and the
// class beside it still works (tests/game_library.rs).
#include <nos/actor.hpp>

#include <stdexcept>

class Thrower : public nos::Actor {
public:
    Thrower() { throw std::runtime_error("Thrower: not today"); }
};

class Steady : public nos::Actor {
public:
    float speed = 1.0f;
    static void fields(nos::Fields<Steady>& f) { f.add("speed", &Steady::speed); }
};

extern "C" const NosClass* const* thrower_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(Thrower), NOS_CLASS(Steady)};
    *count = 2;
    return list;
}
