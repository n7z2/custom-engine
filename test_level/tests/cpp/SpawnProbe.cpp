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
#include <nos/actor.hpp>

class SpawnProbe : public nos::Actor {
public:
    static constexpr bool ticks = false;
    bool child = false;
    std::string label;
    std::string prefab;

    static void fields(nos::Fields<SpawnProbe>& f) {
        f.add("child", &SpawnProbe::child);
        f.add("label", &SpawnProbe::label);
        f.add("prefab", &SpawnProbe::prefab).asset(nos::AssetKind::Prefab);
    }

    void on_begin() override {
        if (child) {
            tags.add(self, "Child");
            tags.add(self, label);
            return;
        }
        nos::Transform at;
        at.translation = nos::Vec3(1.0f, 2.0f, 3.0f);
        nos::LevelObjectData made("Made", at);
        made.tags = {"Spawned"};
        made.with_actor(nos::ActorData("SpawnProbe").set("child", "true").set("label", "\"made\"").set("label2", "(("));
        nos::Entity thing = world.spawn(made);
        if (thing && world.find("Made") == thing && transform.location_of(thing) == at.translation &&
            tags.has(thing, "Spawned")) {
            tags.add(self, "Spawned");
        }
        if (!world.spawn(nos::LevelObjectData("Bad").with_actor(nos::ActorData("NoSuchClass")))) tags.add(self, "Refused");
        if (world.spawn(nos::LevelObjectData("Plain"))) tags.add(self, "Plain");

        nos::Transform there;
        there.translation = nos::Vec3(4.0f, 0.0f, -2.0f);
        there.rotation = nos::Quat::from_rotation_y(1.5707964f);
        for (nos::Entity made_by_prefab : world.spawn_prefab(prefab, there)) tags.add(made_by_prefab, "FromPrefab");
        if (world.spawn_prefab("Prefabs/Not There.prefab.ron").empty()) tags.add(self, "NoPrefab");

        nos::SoundSource custom;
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
        custom.attenuation = nos::Attenuation::box(nos::Vec3(2.0f, 3.0f, 4.0f));
        custom.attenuation->falloff = 5.0f;
        custom.attenuation->curve = nos::FalloffCurve::Steep;
        custom.attenuation->through_walls = 0.1f;
        nos::SoundSource ambient = nos::SoundSource::ambient("Sounds/Ambience/rain_on_window.wav");
        ambient.attenuation.reset();
        nos::Entity once =
            sound.play_with(nos::SoundSource::once("Sounds/Doors/door_locked.wav"), nos::SoundPlace::everywhere());
        nos::Entity set = sound.play_with(custom, nos::SoundPlace::at(at.translation));
        nos::Entity on = sound.play_with(ambient, nos::SoundPlace::on(self));
        if (once && set && on) tags.add(self, "Played");
        if (!sound.play_with(nos::SoundSource::once(""), nos::SoundPlace::everywhere())) tags.add(self, "Silent");
    }
};

extern "C" const NosClass* const* spawn_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(SpawnProbe)};
    *count = 1;
    return list;
}
