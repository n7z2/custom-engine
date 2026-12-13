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
/// Written from general engine functions (look_ray, tags, view, attach,
/// bounds_of, overlap_box, set_solid, widgets): the engine has no E of its own.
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

    void begin_play(ps2::Context& ctx) override;
    void tick(ps2::Context& ctx) override;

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

    /// What E would do now, "" for nothing.
    std::string prompt_for(ps2::Context& ctx, const std::optional<ps2::Hit>& hit);
    void show_prompt(ps2::Context& ctx, const std::string& prompt);
    void pick_up(ps2::Context& ctx, ps2::Entity thing);
    /// Room for what's held, standing on what was hit: sets put_down_at.
    bool room_on(ps2::Context& ctx, const ps2::Hit& on);
    void put_down(ps2::Context& ctx);
};
