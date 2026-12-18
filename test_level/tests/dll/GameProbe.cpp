// A game's library for the tests of loading one (tests/game_library.rs), built by
// build.rs in several ways: as it is, as a debug build (Visual C++'s debug
// runtime), for an older engine API, with a class whose fields() throws,
// needing a DLL of its own (GameProbeHelper.cpp), there beside it or not, and
// changed, for Hot Reload (NOS_PROBE_B: Probe with a field gone, one added and
// another way of starting, and a class more; with NOS_PROBE_CTOR_THROWS too,
// Probe's constructor throws).
#include <nos/actor.hpp>

#include <stdexcept>

#ifdef NOS_PROBE_OLD_API
#undef NOS_API_VERSION
#define NOS_API_VERSION 1
#endif

#ifdef NOS_PROBE_NEEDS_HELPER
extern "C" __declspec(dllimport) float probe_helper_speed();
#endif

class Probe : public nos::Actor {
public:
#ifdef NOS_PROBE_CTOR_THROWS
    Probe() { throw std::runtime_error("Probe: no constructor today"); }
#endif
#ifdef NOS_PROBE_NEEDS_HELPER
    float speed = probe_helper_speed();
#else
    float speed = 2.0f;
#endif
#ifdef NOS_PROBE_B
    float height = 7.0f;
#else
    std::string colour_name = "red";
#endif
    static void fields(nos::Fields<Probe>& f) {
#ifdef NOS_PROBE_THROWS
        if (f.list().empty()) throw std::runtime_error("Probe: no fields today");
#endif
        f.add("speed", &Probe::speed);
#ifdef NOS_PROBE_B
        f.add("height", &Probe::height);
#else
        f.add("colour_name", &Probe::colour_name);
#endif
    }

    // Says which library it is, and where its fields put it.
    void on_begin() override {
        nos::Transform at = transform.get();
#ifdef NOS_PROBE_B
        tags.add(self, "B");
        at.translation = nos::Vec3(speed, height, 0.0f);
#else
        tags.add(self, "A");
        tags.add(self, colour_name);
        at.translation = nos::Vec3(speed, 0.0f, 0.0f);
#endif
        transform.set(at);
    }
};

#ifdef NOS_PROBE_B
class Newcomer : public nos::Actor {
public:
    static void fields(nos::Fields<Newcomer>&) {}
};

NOS_GAME_CLASSES(NOS_CLASS(Newcomer), NOS_CLASS(Probe))
#else
NOS_GAME_CLASSES(NOS_CLASS(Probe))
#endif
