// A game's library for the tests of loading one (tests/game_library.rs), built by
// build.rs in several ways: as it is, as a debug build (Visual C++'s debug
// runtime), for an older engine API, with a class whose fields() throws,
// needing a DLL of its own (GameProbeHelper.cpp), there beside it or not, and
// changed, for Hot Reload (NOS_PROBE_B: Probe with a field gone, one added and
// another way of starting, and a class more; with NOS_PROBE_CTOR_THROWS too,
// Probe's constructor throws). It has kinds of data too: in B, Badge has another
// field and Medal is gone.
#include <nos/actor.hpp>

#include <stdexcept>

#ifdef NOS_PROBE_OLD_API
#undef NOS_API_VERSION
#define NOS_API_VERSION 1
#endif

#ifdef NOS_PROBE_NEEDS_HELPER
extern "C" __declspec(dllimport) float probe_helper_speed();
#endif

struct Badge : nos::GameData {
    std::string title = "plain";
#ifdef NOS_PROBE_B
    std::string metal = "tin";
#else
    int rank = 1;
#endif
    static void fields(nos::Fields<Badge>& f) {
        f.add("title", &Badge::title);
#ifdef NOS_PROBE_B
        f.add("metal", &Badge::metal);
#else
        f.add("rank", &Badge::rank);
#endif
    }
};

#ifndef NOS_PROBE_B
struct Medal : nos::GameData {
    static void fields(nos::Fields<Medal>&) {}
};
#endif

class Probe : public nos::Actor {
public:
    nos::DataRef<Badge> badge;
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
        f.add("badge", &Probe::badge);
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
#ifdef NOS_PROBE_B
        if (badge) tags.add(self, badge->title + " " + badge->metal);
#else
        if (badge) tags.add(self, badge->title + " " + std::to_string(badge->rank));
#endif
    }
};

#ifdef NOS_PROBE_B
class Newcomer : public nos::Actor {
public:
    static void fields(nos::Fields<Newcomer>&) {}
};

NOS_GAME_CLASSES(NOS_CLASS(Newcomer), NOS_CLASS(Probe), NOS_DATA(Badge))
#else
NOS_GAME_CLASSES(NOS_CLASS(Probe), NOS_DATA(Badge), NOS_DATA(Medal))
#endif
