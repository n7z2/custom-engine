#pragma once
#include <ps2/actor.hpp>

/// The player's hands: what E does with what the player looks at, chosen by its
/// tags. Attach it to the Player. Shows `widget` over the view, with the
/// crosshair and "[E] ..." in its text part "Prompt".
///
/// - "Pickup": picked up and held in front of the view, attached to it, until E
///   puts it down on a surface facing up with room for it.
/// - "Door": sent "use"; "Open" or "Close" by whether it's tagged "Open".
/// - "Usable": sent "use", for any class of the game that does something on E.
///
/// Written from general engine functions (camera.view_point, physics.cast_ray,
/// tags, camera.object, transform.attach, bounds_of, physics.overlap_box,
/// set_collision_enabled, widgets): the engine has no E of its own.
class Hands : public ps2::Actor {
public:
    /// How far away things can be used, in metres.
    float reach = 2.5f;
    /// The crosshair and prompt, a widget file.
    std::string widget = "widgets/hands.widget.ron";
    /// Where a held thing is: metres in front of the eyes, and below them.
    float hold_distance = 0.55f;
    float hold_below = 0.2f;
    /// How far above the surface a thing is put down.
    float put_down_lift = 0.02f;
    /// Sound files or folders.
    std::string pick_up_sound;
    std::string put_down_sound;

    static void fields(ps2::Fields<Hands>& f) {
        f.add("reach", &Hands::reach);
        f.add("widget", &Hands::widget);
        f.add("hold_distance", &Hands::hold_distance);
        f.add("hold_below", &Hands::hold_below);
        f.add("put_down_lift", &Hands::put_down_lift);
        f.add("pick_up_sound", &Hands::pick_up_sound);
        f.add("put_down_sound", &Hands::put_down_sound);
    }

    void on_begin() override;
    void on_tick(float dt) override;

private:
    ps2::Entity hud;
    std::string shown;
    /// What's carried and how it lay before: its turn, the box it fills from its
    /// origin, and where it would go down now.
    ps2::Entity held;
    ps2::Quat rest_rotation;
    ps2::Vec3 rest_middle;
    ps2::Vec3 rest_half_size;
    ps2::Vec3 put_down_at;

    /// What the player looks at, within reach.
    std::optional<ps2::Hit> look_at();
    /// What E would do now, "" for nothing.
    std::string prompt_for(const std::optional<ps2::Hit>& hit);
    void show_prompt(const std::string& prompt);
    void pick_up(ps2::Entity thing);
    /// Room for what's held, standing on what was hit: sets put_down_at.
    bool room_on(const ps2::Hit& on);
    void put_down();
};
