// The class of CommentProbe.h, with the comments the header tool read from it.
#include "CommentProbe.h"

#include "ps2_field_comments.h"

extern "C" const Ps2Class* const* comment_probe_test_classes(uint32_t* count) {
    static const Ps2Class* const list[] = {PS2_CLASS(CommentProbe)};
    *count = 1;
    return list;
}
