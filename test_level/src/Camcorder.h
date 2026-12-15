#pragma once
#include <ps2/actor.hpp>

/// The camcorder over the player's view while playing, made from code: `label`
/// at the top left, a blinking red dot and "REC" at the top right, the clock
/// (running from `start`, "HH:MM:SS") and `date` at the bottom left, and a
/// battery at the bottom right. Sizes are in pixels of a 480-line picture.
class Camcorder : public ps2::Actor {
public:
    std::string label = "CAM 2";
    std::string start = "03:14:07";
    std::string date = "OCT. 31 1998";

    static void fields(ps2::Fields<Camcorder>& f) {
        f.add("label", &Camcorder::label).tooltip("At the top left.");
        f.add("start", &Camcorder::start).tooltip("Where the clock starts, \"HH:MM:SS\".");
        f.add("date", &Camcorder::date).tooltip("Under the clock.");
    }

    void on_begin() override;
    void on_tick(float dt) override;
    void on_end() override;

private:
    ps2::Entity root;
    /// The clock's text.
    ps2::Entity clock;
    float seconds = 0.0f;
    long showing = -1;

    void make_widget();
    /// Writing in the camcorder's look, in `parent`.
    ps2::Entity add_text(ps2::Entity parent, const std::string& name, const std::string& text);
    /// A battery with three cells, at the bottom right.
    void add_battery();
};
