// A class only for tests/classes.rs, not one of the Apartment's: world.spawn
// and sound.play_with from C++. As it begins it:
// - spawns "Made" at (1, 2, 3), tagged "Spawned", a SpawnProbe with `child`
//   on and `label` "made" (and a field that can't be read, left out), and tags
//   itself "Spawned" if world.find and transform.location_of find it there with
//   its tag; the child tags itself "Child" and its label as it begins;
// - "Refused" if a class there's none of gives nothing, "Plain" if an object
//   without a class is made;
// - spawns the prefab `prefab` (a field, as chosen in Details) at (4, 0, -2)
//   turned a quarter to the left, tagging what it made "FromPrefab", and
//   "NoPrefab" if a file that isn't there makes nothing;
// - plays three sounds: SoundSource::once everywhere, one with every setting
//   changed at Made, SoundSource::ambient without attenuation on itself; tags
//   "Played" if each gives a voice, "Silent" if an empty sound gives none.
#include <ps2/actor.hpp>

class SpawnProbe : public ps2::Actor {
public:
    static constexpr bool ticks = false;
    bool child = false;
    std::string label;
    std::string prefab;

    static void fields(ps2::Fields<SpawnProbe>& f) {
        f.add("child", &SpawnProbe::child);
        f.add("label", &SpawnProbe::label);
        f.add("prefab", &SpawnProbe::prefab).asset(ps2::AssetKind::Prefab);
    }

    void on_begin() override {
        if (child) {
            tags.add(self, "Child");
            tags.add(self, label);
            return;
        }
        ps2::Transform at;
        at.translation = ps2::Vec3(1.0f, 2.0f, 3.0f);
        ps2::LevelObjectData made("Made", at);
        made.tags = {"Spawned"};
        made.with_actor(ps2::ActorData("SpawnProbe").set("child", "true").set("label", "\"made\"").set("label2", "(("));
        ps2::Entity thing = world.spawn(made);
        if (thing && world.find("Made") == thing && transform.location_of(thing) == at.translation &&
            tags.has(thing, "Spawned")) {
            tags.add(self, "Spawned");
        }
        if (!world.spawn(ps2::LevelObjectData("Bad").with_actor(ps2::ActorData("NoSuchClass")))) tags.add(self, "Refused");
        if (world.spawn(ps2::LevelObjectData("Plain"))) tags.add(self, "Plain");

        ps2::Transform there;
        there.translation = ps2::Vec3(4.0f, 0.0f, -2.0f);
        there.rotation = ps2::Quat::from_rotation_y(1.5707964f);
        for (ps2::Entity made_by_prefab : world.spawn_prefab(prefab, there)) tags.add(made_by_prefab, "FromPrefab");
        if (world.spawn_prefab("Prefabs/Not There.prefab.ron").empty()) tags.add(self, "NoPrefab");

        ps2::SoundSource custom;
        custom.sound = "Sounds/Doors/door_unlock.wav";
        custom.volume = 0.5f;
        custom.pitch = 1.5f;
        custom.vary_volume = 0.2f;
        custom.vary_pitch = 0.1f;
        custom.looping = true;
        custom.pause[0] = 1.0f;
        custom.pause[1] = 2.0f;
        custom.fade = 0.25f;
        custom.group = "Music";
        custom.attenuation = ps2::Attenuation::box(ps2::Vec3(2.0f, 3.0f, 4.0f));
        custom.attenuation->falloff = 5.0f;
        custom.attenuation->curve = ps2::FalloffCurve::Steep;
        custom.attenuation->through_walls = 0.1f;
        ps2::SoundSource ambient = ps2::SoundSource::ambient("Sounds/Ambience/rain_on_window.wav");
        ambient.attenuation.reset();
        ps2::Entity once =
            sound.play_with(ps2::SoundSource::once("Sounds/Doors/door_locked.wav"), ps2::SoundPlace::everywhere());
        ps2::Entity set = sound.play_with(custom, ps2::SoundPlace::at(at.translation));
        ps2::Entity on = sound.play_with(ambient, ps2::SoundPlace::on(self));
        if (once && set && on) tags.add(self, "Played");
        if (!sound.play_with(ps2::SoundSource::once(""), ps2::SoundPlace::everywhere())) tags.add(self, "Silent");
    }
};

extern "C" const Ps2Class* const* spawn_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(SpawnProbe)};
    *count = 1;
    return list;
}
