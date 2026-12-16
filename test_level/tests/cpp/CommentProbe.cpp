// The class of CommentProbe.h, with the comments the header tool read from it.
#include "CommentProbe.h"

#include "nos_field_comments.h"

extern "C" const NosClass* const* comment_probe_test_classes(uint32_t* count) {
    static const NosClass* const list[] = {NOS_CLASS(CommentProbe)};
    *count = 1;
    return list;
}
