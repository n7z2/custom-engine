// A game's library for the tests of loading one (tests/game_library.rs), built by
// build.rs in several ways: as it is, as a debug build (Visual C++'s debug
// runtime), for an older engine API, with a class whose fields() throws, and
// needing a DLL of its own (GameProbeHelper.cpp), there beside it or not.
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
#ifdef NOS_PROBE_NEEDS_HELPER
    float speed = probe_helper_speed();
#else
    float speed = 2.0f;
#endif
    static void fields(nos::Fields<Probe>& f) {
#ifdef NOS_PROBE_THROWS
        if (f.list().empty()) throw std::runtime_error("Probe: no fields today");
#endif
        f.add("speed", &Probe::speed);
    }
};

NOS_GAME_CLASSES(NOS_CLASS(Probe))
