// A DLL a game's library needs, as a game ships its own beside it in Binaries/
// (FMOD, Steam): GameProbeNeeds.dll uses it (tests/game_library.rs).
extern "C" __declspec(dllexport) float probe_helper_speed() { return 3.0f; }
