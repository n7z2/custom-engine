#pragma once
#include <ps2/actor.hpp>

/// The camcorder over the player's view while playing: shows `widget` and runs
/// its clock, a text part named `clock`, from `start` ("HH:MM:SS").
class Camcorder : public ps2::Actor {
public:
    /// A widget file in assets/.
    std::string widget = "widgets/camcorder.widget.ron";
    /// The name of the clock's text in the widget.
    std::string clock = "Clock";
    std::string start = "03:14:07";

    static void fields(ps2::Fields<Camcorder>& f) {
        f.add("widget", &Camcorder::widget);
        f.add("clock", &Camcorder::clock);
        f.add("start", &Camcorder::start);
    }

    void begin_play(ps2::Context& ctx) override;
    void tick(ps2::Context& ctx) override;
    void end_play(ps2::Context& ctx) override;

private:
    ps2::Entity shown;
    float seconds = 0.0f;
    long showing = -1;
};
