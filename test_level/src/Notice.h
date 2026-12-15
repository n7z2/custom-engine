#pragma once
#include <ps2/actor.hpp>

/// A paper notice, on a Panel placed in the level (Add > Things > Panel, glow
/// off so the room lights it): makes its own widget on the panel from code, a
/// `title` in red over a line, its `lines` (an array: a row each in Details, an
/// empty one for a gap) and who `signed` it at the bottom right. Sizes are in
/// the panel's own pixels (240 lines high in the Apartment).
class Notice : public ps2::Actor {
public:
    std::string title = "NOTICE";
    std::vector<std::string> lines;
    std::string signed_by;

    static void fields(ps2::Fields<Notice>& f) {
        f.add("title", &Notice::title).tooltip("In red, over a line.");
        f.add("lines", &Notice::lines).tooltip("A row each; an empty one for a gap.");
        f.add("signed_by", &Notice::signed_by).tooltip("At the bottom right.");
    }

    void on_begin() override;
};
