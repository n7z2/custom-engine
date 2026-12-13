/* The engine's C interface for game code. Mirrors crates/ps2_engine/src/actor/cpp.rs:
 * change both together, and raise PS2_API_VERSION when Ps2Api changes.
 * C++ games include <ps2/actor.hpp> instead, which wraps all of this. */
#ifndef PS2_ENGINE_H
#define PS2_ENGINE_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define PS2_API_VERSION 6

/* An object in the level; 0 means none. */
typedef uint64_t Ps2Entity;

typedef struct Ps2Vec3 { float x, y, z; } Ps2Vec3;
typedef struct Ps2Quat { float x, y, z, w; } Ps2Quat;
typedef struct Ps2Transform {
    Ps2Vec3 translation;
    Ps2Quat rotation;
    Ps2Vec3 scale;
} Ps2Transform;

/* What a ray hit: the level object (its root), where, the way the surface
   faces, how far. Its tags: has_tag. */
typedef struct Ps2Hit {
    Ps2Entity object;
    Ps2Vec3 point;
    Ps2Vec3 normal;
    float distance;
} Ps2Hit;

/* A box lined up with the world's axes. */
typedef struct Ps2Bounds {
    Ps2Vec3 center;
    Ps2Vec3 half_size;
} Ps2Bounds;

/* Where show_widget shows a widget. */
enum { PS2_SCREEN = 0 };

enum { PS2_FLOAT = 0, PS2_INT = 1, PS2_BOOL = 2, PS2_TEXT = 3 };

typedef struct Ps2Field {
    const char* name;
    uint32_t kind;
} Ps2Field;

typedef struct Ps2Value {
    double number;
    bool boolean;
    const char* text;
} Ps2Value;

typedef struct Ps2Api Ps2Api;

typedef struct Ps2Context {
    const Ps2Api* api;
    void* inner;
} Ps2Context;

struct Ps2Api {
    uint32_t version;
    Ps2Entity (*entity)(void*);
    float (*dt)(void*);
    float (*time)(void*);
    bool (*key_pressed)(void*, const char* key);
    bool (*key_just_pressed)(void*, const char* key);
    void (*send)(void*, Ps2Entity to, const char* event);
    void (*after)(void*, float seconds, const char* event);
    Ps2Entity (*play_sound)(void*, const char* sound);
    void (*start_sound)(void*, Ps2Entity object);
    void (*stop_sound)(void*, Ps2Entity what, float seconds);
    Ps2Transform (*transform)(void*);
    void (*set_transform)(void*, Ps2Transform transform);
    bool (*transform_of)(void*, Ps2Entity of, Ps2Transform* out);
    bool (*set_transform_of)(void*, Ps2Entity of, Ps2Transform transform);
    float (*distance_to)(void*, Ps2Entity to);
    Ps2Entity (*find)(void*, const char* name);
    Ps2Entity (*player)(void*);
    void (*destroy)(void*, Ps2Entity what);
    void (*walk)(void*, Ps2Vec3 direction);
    void (*walk_to)(void*, Ps2Vec3 point, float stop_at);
    bool (*can_see)(void*, Ps2Entity target);
    bool (*seen_by_player)(void*);
    float (*walk_speed_of)(void*, Ps2Entity of);
    bool (*set_walk_speed_of)(void*, Ps2Entity of, float speed);
    void (*log)(void*, uint32_t level, const char* message);
    /* A widget file over the player's view (space PS2_SCREEN); its handle. */
    Ps2Entity (*show_widget)(void*, const char* widget, uint32_t space);
    void (*hide_widget)(void*, Ps2Entity widget);
    void (*set_widget_text)(void*, Ps2Entity widget, const char* part, const char* text);
    /* Tags: "Item.Key" matches Item.Key.Red too. */
    bool (*has_tag)(void*, Ps2Entity of, const char* tag);
    uint32_t (*tag_count)(void*, Ps2Entity of);
    /* Copies tag `index` into `out` (`size` bytes with the NUL), cut if it doesn't
       fit; returns its whole length without the NUL, 0 if there's none. */
    uint32_t (*tag_of)(void*, Ps2Entity of, uint32_t index, char* out, uint32_t size);
    /* Puts up to `max` objects with the tag in `out`, in the Outliner's order;
       returns how many there are in all. */
    uint32_t (*find_all_tagged)(void*, const char* tag, Ps2Entity* out, uint32_t max);
    /* Until play stops. */
    void (*add_tag)(void*, Ps2Entity of, const char* tag);
    void (*remove_tag)(void*, Ps2Entity of, const char* tag);
    /* The first solid thing along a ray, leaving out this actor and `ignore_count`
       objects at `ignore`; fills `out` (may be NULL) and returns true if it hit. */
    bool (*ray)(void*, Ps2Vec3 from, Ps2Vec3 direction, float max, const Ps2Entity* ignore,
                uint32_t ignore_count, Ps2Hit* out);
    /* The same from the player's eyes the way they look, leaving out the player. */
    bool (*look_ray)(void*, float max, Ps2Hit* out);
    /* Where the player's view is and the way it faces. */
    Ps2Transform (*view_transform)(void*);
    /* Not solid: walked through and missed by rays, until play stops. */
    void (*set_solid)(void*, Ps2Entity of, bool solid);
    /* The player's camera, to attach things to; 0 if there's none. */
    Ps2Entity (*view)(void*);
    /* Moves and turns `child` with `parent`, `offset` from it, until detach or
       play stops. */
    void (*attach)(void*, Ps2Entity child, Ps2Entity parent, Ps2Transform offset);
    /* Lets go of it where it is. */
    void (*detach)(void*, Ps2Entity child);
    /* The box its meshes fill; fills `out` (may be NULL), false if it has none. */
    bool (*bounds_of)(void*, Ps2Entity of, Ps2Bounds* out);
    /* The solid objects in a box, leaving out this actor and `ignore_count`
       objects at `ignore`, nearest first; puts up to `max` in `out` and returns
       how many there are in all. */
    uint32_t (*overlap_box)(void*, Ps2Vec3 center, Ps2Vec3 half_size, Ps2Quat rotation,
                            const Ps2Entity* ignore, uint32_t ignore_count, Ps2Entity* out,
                            uint32_t max);
    /* How surfaces are drawn (0 lit, 1 unlit, 2 wireframe, 3 lit wireframe,
       4 lighting only, 5 light complexity, 6 collision, 7 vertex colours,
       8 baked lighting), until play stops; an unknown one is left alone. */
    void (*set_draw_mode)(void*, uint32_t mode);
    uint32_t (*draw_mode)(void*);
    /* Whether 0 fog, 1 the sky or 2 particles are drawn, until play stops. */
    void (*set_show_flag)(void*, uint32_t flag, bool on);
    bool (*show_flag)(void*, uint32_t flag);
};

typedef struct Ps2Class {
    const char* name;
    const Ps2Field* fields;
    uint32_t field_count;
    bool ticks;
    /* What the class is built on: "Character" (walks, collides, climbs steps), or NULL. */
    const char* base;
    void* (*create)(void);
    void (*destroy)(void* object);
    void (*get_field)(void* object, uint32_t index, Ps2Value* out);
    void (*set_field)(void* object, uint32_t index, const Ps2Value* value);
    void (*begin_play)(void* object, Ps2Context* ctx);
    void (*tick)(void* object, Ps2Context* ctx);
    void (*on_event)(void* object, Ps2Context* ctx, const char* event, Ps2Entity from);
    void (*end_play)(void* object, Ps2Context* ctx);
} Ps2Class;

#ifdef __cplusplus
}
#endif

#endif
