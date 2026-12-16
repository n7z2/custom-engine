#pragma once
#include <nos/actor.hpp>

/// A class only for tests/classes.rs, not one of the Apartment's: tooltips read
/// from the /// comments above its fields by the engine's header tool (build.rs
/// runs it on tests/cpp/*.h), and names shown as Unreal shows them.
class CommentProbe : public nos::Actor {
public:
    static constexpr bool ticks = false;
    /// Read from its comment,
    /// over two lines.
    float range = 5.0f;
    /// Not shown: the tooltip given in code wins.
    bool lit = false;
    /// Given to the field f.add names "start".
    std::string start_time;
    // A plain comment: no tooltip.
    std::string signed_by;
    int count = 0;  ///< After it, on its line; shown as "How Many".
    /** In degrees: 90°. */
    float angle = 90.0f;

    static void fields(nos::Fields<CommentProbe>& f) {
        f.add("range", &CommentProbe::range);
        f.add("lit", &CommentProbe::lit).tooltip("Said in code.");
        f.add("start", &CommentProbe::start_time);
        f.add("signed_by", &CommentProbe::signed_by);
        f.add("count", &CommentProbe::count).display_name("How Many");
        f.add("angle", &CommentProbe::angle);
    }
};
