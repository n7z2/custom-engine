#pragma once
#include <nos/actor.hpp>

/// The camcorder over the player's view while playing, made from code: `label`
/// at the top left, a blinking red dot and "REC" at the top right, the clock
/// (running from `start`, "HH:MM:SS") and `date` at the bottom left, and a
/// battery at the bottom right. Sizes are in pixels of a 480-line picture.
class Camcorder : public nos::Actor {
public:
    /// At the top left.
    std::string label = "CAM 2";
    /// Where the clock starts, "HH:MM:SS".
    std::string start = "03:14:07";
    /// Under the clock.
    std::string date = "OCT. 31 1998";

    static void fields(nos::Fields<Camcorder>& f) {
        f.add("label", &Camcorder::label);
        f.add("start", &Camcorder::start);
        f.add("date", &Camcorder::date);
    }

    void on_begin() override;
    void on_tick(float dt) override;
    void on_end() override;

private:
    nos::Entity root;
    /// The clock's text.
    nos::Entity clock;
    float seconds = 0.0f;
    long showing = -1;

    void make_widget();
    /// Writing in the camcorder's look, in `parent`.
    nos::Entity add_text(nos::Entity parent, const std::string& name, const std::string& text);
    /// A battery with three cells, at the bottom right.
    void add_battery();
};
