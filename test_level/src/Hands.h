#pragma once
#include <ps2/actor.hpp>

/// The player's hands: what E does with what the player looks at, chosen by its
/// tags. Put it on an object of its own (the Apartment's "Hands", an Empty
/// next to the Player): it works for whoever world.player_pawn() is, while the
/// Player's own class is PlayerCharacter. Makes its own widget over the view from code:
/// a crosshair in the middle and "[E] ..." under it (the text element "Prompt").
///
/// - "Pickup": picked up and held in front of the view, attached to it, until E
///   puts it down on a surface facing up with room for it.
/// - "Door": sent "use"; "Open" or "Close" by whether it's tagged "Open".
/// - "Usable": sent "use", for any class of the game that does something on E.
/// - A Panel's widgets (a keypad): the widget pointer is aimed where the player
///   looks, and E presses its buttons like a mouse button.
///
/// E is the action "Use", bound to `use_key` in the mapping context "Hands"
/// (input.bind_key, add_context); the prompt shows the key bound to it now.
///
/// Written from general engine functions (input actions, camera.view_point, physics.cast_ray,
/// tags, camera.object, transform.attach, bounds_of, physics.overlap_box,
/// set_collision_enabled, widgets.create_on_screen / add / set_text,
/// widgets.aim_pointer / press_pointer / release_pointer): the engine has no E
/// of its own.
class Hands : public ps2::Actor {
public:
    /// The key bound to the action "Use".
    std::string use_key = "E";
    /// How far away things can be used, in metres.
    float reach = 2.5f;
    /// The prompt's height in design pixels (of a 480-line picture), and the
    /// crosshair's side.
    float prompt_size = 22.0f;
    float crosshair_size = 3.0f;
    /// Where a held thing is: metres in front of the eyes, and below them.
    float hold_distance = 0.55f;
    float hold_below = 0.2f;
    /// How far above the surface a thing is put down.
    float put_down_lift = 0.02f;
    /// Sound files or folders.
    std::string pick_up_sound;
    std::string put_down_sound;

    static void fields(ps2::Fields<Hands>& f) {
        f.add("use_key", &Hands::use_key).tooltip("The key bound to the action \"Use\".");
        f.add("reach", &Hands::reach).tooltip("How far away things can be used.").units(ps2::Unit::Metres).clamp_min(0);
        f.add("prompt_size", &Hands::prompt_size)
            .tooltip("The prompt's height, in pixels of a 480-line picture.")
            .units(ps2::Unit::Pixels)
            .clamp_min(1);
        f.add("crosshair_size", &Hands::crosshair_size)
            .tooltip("The crosshair's side, in pixels of a 480-line picture.")
            .units(ps2::Unit::Pixels)
            .clamp_min(0);
        f.add("hold_distance", &Hands::hold_distance).tooltip("How far in front of the eyes a held thing is.").units(ps2::Unit::Metres);
        f.add("hold_below", &Hands::hold_below).tooltip("How far below the eyes a held thing is.").units(ps2::Unit::Metres);
        f.add("put_down_lift", &Hands::put_down_lift).tooltip("How far above the surface a thing is put down.").units(ps2::Unit::Metres);
        f.add("pick_up_sound", &Hands::pick_up_sound).tooltip("Played as a thing is picked up.").asset(ps2::AssetKind::Sound);
        f.add("put_down_sound", &Hands::put_down_sound).tooltip("Played as a thing is put down.").asset(ps2::AssetKind::Sound);
    }

    void on_begin() override;
    void on_tick(float dt) override;

private:
    /// The text element saying what E does, and what it says.
    ps2::Entity prompt_text;
    std::string shown;
    /// What's carried and how it lay before: its turn, the box it fills from its
    /// origin, and where it would go down now.
    ps2::Entity held;
    ps2::Quat rest_rotation;
    ps2::Vec3 rest_middle;
    ps2::Vec3 rest_half_size;
    ps2::Vec3 put_down_at;

    /// Use is down on a panel's widgets.
    bool pressing = false;

    /// The line the player looks along, as far as they reach.
    void view_line(ps2::Vec3& start, ps2::Vec3& end);
    /// What the player looks at, within reach.
    std::optional<ps2::Hit> look_at();
    /// Aims the widget pointer at a panel looked at and presses it with E;
    /// whether it's on one.
    bool use_panels();
    /// What E would do now, "" for nothing.
    std::string prompt_for(const std::optional<ps2::Hit>& hit);
    /// The crosshair and the prompt, over the player's view.
    void make_widget();
    void show_prompt(const std::string& prompt);
    void pick_up(ps2::Entity thing);
    /// Room for what's held, standing on what was hit: sets put_down_at.
    bool room_on(const ps2::Hit& on);
    void put_down();
};
