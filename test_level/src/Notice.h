#pragma once
#include <nos/actor.hpp>

/// A paper notice, on a Panel placed in the level (Add > Things > Panel, glow
/// off so the room lights it): makes its own widget on the panel from code, a
/// `title` in red over a line, its `lines` (an array: a row each in Details, an
/// empty one for a gap) and who `signed` it at the bottom right. Sizes are in
/// the panel's own pixels (240 lines high in the Apartment).
class Notice : public nos::Actor {
public:
    /// In red, over a line.
    std::string title = "NOTICE";
    /// A row each; an empty one for a gap.
    std::vector<std::string> lines;
    /// At the bottom right.
    std::string signed_by;

    static void fields(nos::Fields<Notice>& f) {
        f.add("title", &Notice::title);
        f.add("lines", &Notice::lines);
        f.add("signed_by", &Notice::signed_by);
    }

    void on_begin() override;
};
