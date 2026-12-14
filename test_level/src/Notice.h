#pragma once
#include <ps2/actor.hpp>

/// A paper notice, on a Panel placed in the level (Add > Things > Panel, glow
/// off so the room lights it): makes its own widget on the panel from code, a
/// `title` in red over a line, the `text` (lines split with \n) and who `signed`
/// it at the bottom right. Sizes are in the panel's own pixels (240 lines high
/// in the Apartment).
class Notice : public ps2::Actor {
public:
    std::string title = "NOTICE";
    std::string text;
    std::string signed_by;

    static void fields(ps2::Fields<Notice>& f) {
        f.add("title", &Notice::title);
        f.add("text", &Notice::text);
        f.add("signed_by", &Notice::signed_by);
    }

    void on_begin() override;
};
