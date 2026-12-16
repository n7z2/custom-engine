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

#define PS2_API_VERSION 32

/* An object in the level; 0 means none. */
typedef uint64_t Ps2Entity;

typedef struct Ps2Vec3 { float x, y, z; } Ps2Vec3;
typedef struct Ps2Quat { float x, y, z, w; } Ps2Quat;
/* Four numbers, such as a screen effect's vector or colour setting. */
typedef struct Ps2Vec4 { float x, y, z, w; } Ps2Vec4;
/* A size in pixels, such as a screen resolution. */
typedef struct Ps2UVec2 { uint32_t x, y; } Ps2UVec2;
typedef struct Ps2Transform {
    Ps2Vec3 translation;
    Ps2Quat rotation;
    Ps2Vec3 scale;
} Ps2Transform;

/* What physics_cast_ray hit: the level object (its root), where, the way the
   surface faces, how far from the start. Its tags: tags_has. */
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

/* A collision volume for physics_set_volume: blocks nothing, tells the class
   what comes in and goes out (Unreal: Box, Sphere and Capsule Collision).
   `half_size` for PS2_VOLUME_BOX, `radius` for PS2_VOLUME_SPHERE, `radius` and
   `half_height` (rounded end included) for PS2_VOLUME_CAPSULE; `offset` from the
   object in its own directions; Static objects (walls, floors) never count;
   `triggered_by` names the trigger filter saying which kinds of object count
   ("Anything", "Only Characters" or one of Project Settings > Collision; NULL
   or "" for Anything); only objects with the tag `only_tag` (NULL or "" for
   any). */
enum { PS2_VOLUME_BOX = 0, PS2_VOLUME_SPHERE = 1, PS2_VOLUME_CAPSULE = 2 };
typedef struct Ps2Volume {
    uint32_t shape;
    Ps2Vec3 half_size;
    float radius;
    float half_height;
    Ps2Vec3 offset;
    const char* triggered_by;
    const char* only_tag;
} Ps2Volume;

/* How far a sound carries, for sound_play_with (Unreal: Sound Attenuation):
   full volume within `radius` (PS2_SOUND_SPHERE) or a box of `size`
   (PS2_SOUND_BOX, turning with what it's on), then `falloff` metres to
   silence along `curve`; `through_walls` 0 (nothing) to 1 (all) gets through
   walls and closed doors. */
enum { PS2_SOUND_SPHERE = 0, PS2_SOUND_BOX = 1 };
enum { PS2_FALLOFF_LINEAR = 0, PS2_FALLOFF_NATURAL = 1, PS2_FALLOFF_STEEP = 2 };
typedef struct Ps2Attenuation {
    uint32_t shape;
    float radius;
    Ps2Vec3 size;
    float falloff;
    uint32_t curve;
    float through_walls;
} Ps2Attenuation;

/* A sound and how it plays, for sound_play_with: `sound` a file of assets/ or
   a folder to pick from; volume and pitch 1 as recorded, `vary_*` a random
   share more or less each time; looping with a random pause between
   `pause_min` and `pause_max` seconds; `fade` seconds in and out; `group` a
   sound group of Project Settings > Sound (NULL or "" for the default one);
   without `has_attenuation` equally loud everywhere. */
typedef struct Ps2SoundSource {
    const char* sound;
    float volume;
    float pitch;
    float vary_volume;
    float vary_pitch;
    bool looping;
    float pause_min;
    float pause_max;
    float fade;
    const char* group;
    bool has_attenuation;
    Ps2Attenuation attenuation;
} Ps2SoundSource;

/* Where a sound comes from: nowhere in particular (PS2_SOUND_EVERYWHERE), the
   point `at` (PS2_SOUND_AT), or following the object `on` (PS2_SOUND_ON). */
enum { PS2_SOUND_EVERYWHERE = 0, PS2_SOUND_AT = 1, PS2_SOUND_ON = 2 };
typedef struct Ps2SoundPlace {
    uint32_t kind;
    Ps2Vec3 at;
    Ps2Entity on;
} Ps2SoundPlace;

/* A field's value written as in code ("2.5", "true", "\"text\"", another
   object by its name in quotes), for Ps2LevelObjectData. */
typedef struct Ps2FieldText {
    const char* name;
    const char* value;
} Ps2FieldText;

/* An object for world_spawn: an empty one named `name` at `transform`, with
   `tag_count` tags, and the class `class_name` (NULL or "" for none) with
   `field_count` fields that differ from the class's defaults. */
typedef struct Ps2LevelObjectData {
    const char* name;
    Ps2Transform transform;
    const char* const* tags;
    uint32_t tag_count;
    const char* class_name;
    const Ps2FieldText* fields;
    uint32_t field_count;
} Ps2LevelObjectData;

/* What nav_move_to gives back (Unreal: EPathFollowingRequestResult). */
enum { PS2_MOVE_FAILED = 0, PS2_MOVE_AT_GOAL = 1, PS2_MOVE_DONE = 2 };

/* How a move ended, for on_move_done (Unreal: EPathFollowingResult). */
enum { PS2_MOVE_ARRIVED = 0, PS2_MOVE_BLOCKED = 1, PS2_MOVE_STOPPED = 2 };

/* How the game's window covers the screen, for settings_set_window_mode
   (Unreal: EWindowMode Windowed, WindowedFullscreen, Fullscreen). */
enum { PS2_WINDOWED = 0, PS2_BORDERLESS = 1, PS2_FULLSCREEN = 2 };

/* What widgets_add makes (Unreal: UCanvasPanel, UHorizontalBox, UVerticalBox,
   UOverlay, UUniformGridPanel, UScrollBox, UTextBlock, UImage, UBorder,
   UButton, UProgressBar, USpacer, UCheckBox, USlider, UEditableTextBox). */
enum {
    PS2_WIDGET_CANVAS = 0,
    PS2_WIDGET_ROW = 1,
    PS2_WIDGET_COLUMN = 2,
    PS2_WIDGET_OVERLAY = 3,
    PS2_WIDGET_GRID = 4,
    PS2_WIDGET_SCROLL_BOX = 5,
    PS2_WIDGET_TEXT = 6,
    PS2_WIDGET_IMAGE = 7,
    PS2_WIDGET_BOX = 8,
    PS2_WIDGET_BUTTON = 9,
    PS2_WIDGET_PROGRESS_BAR = 10,
    PS2_WIDGET_SPACER = 11,
    PS2_WIDGET_CHECK_BOX = 12,
    PS2_WIDGET_SLIDER = 13,
    PS2_WIDGET_TEXT_BOX = 14
};

/* Where in a canvas an element is placed from, for widgets_set_anchor. */
enum {
    PS2_ANCHOR_TOP_LEFT = 0,
    PS2_ANCHOR_TOP = 1,
    PS2_ANCHOR_TOP_RIGHT = 2,
    PS2_ANCHOR_LEFT = 3,
    PS2_ANCHOR_CENTRE = 4,
    PS2_ANCHOR_RIGHT = 5,
    PS2_ANCHOR_BOTTOM_LEFT = 6,
    PS2_ANCHOR_BOTTOM = 7,
    PS2_ANCHOR_BOTTOM_RIGHT = 8,
    PS2_ANCHOR_STRETCH = 9
};

/* Where along a side, for widgets_set_alignment. */
enum { PS2_ALIGN_START = 0, PS2_ALIGN_CENTRE = 1, PS2_ALIGN_END = 2, PS2_ALIGN_FILL = 3 };

/* How a fade or move speeds up and slows down, for widgets_play_fade and
   widgets_play_move (Unreal: EEasingFunc Linear, EaseIn, EaseOut, EaseInOut). */
enum { PS2_EASE_LINEAR = 0, PS2_EASE_IN = 1, PS2_EASE_OUT = 2, PS2_EASE_IN_OUT = 3 };

/* How a control changed, for widgets_on_changed and on_changed (Unreal:
   OnCheckStateChanged, OnValueChanged, OnTextChanged, OnTextCommitted). */
enum { PS2_CHANGED_CHECKED = 0, PS2_CHANGED_VALUE = 1, PS2_CHANGED_TEXT = 2, PS2_COMMITTED_TEXT = 3 };

/* How the player was done with a text box, for PS2_COMMITTED_TEXT (Unreal:
   ETextCommit OnEnter, OnUserMovedFocus, OnCleared). Escape keeps what's typed. */
enum { PS2_TEXT_COMMIT_ENTER = 0, PS2_TEXT_COMMIT_FOCUS_LOST = 1, PS2_TEXT_COMMIT_ESCAPE = 2 };

/* Who gets the player's mouse and keys, for input_set_mode (Unreal: SetInputMode
   with FInputModeGameOnly, FInputModeGameAndUI, FInputModeUIOnly). */
enum { PS2_INPUT_MODE_GAME = 0, PS2_INPUT_MODE_GAME_AND_WIDGETS = 1, PS2_INPUT_MODE_WIDGETS = 2 };

/* A colour: red, green, blue, alpha, 0 to 1, as a colour picker shows them (sRGB). */
typedef struct Ps2Colour {
    float r, g, b, a;
} Ps2Colour;

/* A field's kind. PS2_OBJECT is another object of the level, a Ps2Entity (Unreal:
   a TObjectPtr<AActor> property). PS2_ARRAY added to one of the others is an
   array of it: PS2_ARRAY | PS2_FLOAT is a std::vector<float> (Unreal: a TArray<T>
   property). */
enum { PS2_FLOAT = 0, PS2_INT = 1, PS2_BOOL = 2, PS2_TEXT = 3, PS2_OBJECT = 4, PS2_ARRAY = 16 };

/* Ps2Field::units: the unit of a number, shown after it in Details (Unreal: the
   Units metadata, EUnit). */
enum {
    PS2_UNIT_NONE = 0,
    PS2_UNIT_METRES = 1,
    PS2_UNIT_DEGREES = 2,
    PS2_UNIT_RADIANS = 3,
    PS2_UNIT_SECONDS = 4,
    PS2_UNIT_KILOGRAMS = 5,
    PS2_UNIT_METRES_PER_SECOND = 6,
    PS2_UNIT_DEGREES_PER_SECOND = 7,
    PS2_UNIT_PERCENT = 8,
    PS2_UNIT_PIXELS = 9
};

/* Ps2Field::asset: the kind of file of assets/ a text names, so Details shows an
   asset picker (Unreal: a TSoftObjectPtr<USoundBase> property). */
enum { PS2_ASSET_NONE = 0, PS2_ASSET_SOUND = 1, PS2_ASSET_TEXTURE = 2, PS2_ASSET_VIDEO = 3, PS2_ASSET_MODEL = 4, PS2_ASSET_SHADER = 5, PS2_ASSET_PREFAB = 6 };

/* Ps2Field::flags, together: clamp_min is set, clamp_max is set, hidden (not
   greyed out) while its edit condition isn't met. */
enum { PS2_FIELD_CLAMP_MIN = 1, PS2_FIELD_CLAMP_MAX = 2, PS2_FIELD_EDIT_CONDITION_HIDES = 4 };

/* A field Details shows and levels save, and what Details shows about it besides
   its value (Unreal: the UPROPERTY's meta). */
typedef struct Ps2Field {
    const char* name;
    uint32_t kind;
    /* For PS2_OBJECT (or an array of it): the class the object must have, or
       NULL for any. Unreal: the class in TObjectPtr<ADoor>. */
    const char* object_class;
    /* Shown when the mouse is over its name, or NULL. Unreal: ToolTip. */
    const char* tooltip;
    /* PS2_UNIT_*, for a number (or an array of them). Unreal: Units. */
    uint32_t units;
    /* PS2_ASSET_*, for a text (or an array of them). */
    uint32_t asset;
    /* PS2_FIELD_* */
    uint32_t flags;
    /* The least and most Details sets it to, where flags says so. Unreal:
       ClampMin, ClampMax. */
    double clamp_min;
    double clamp_max;
    /* Another bool field that must be true ("!name": false) for this one to be
       edited, or NULL. Unreal: EditCondition. */
    const char* edit_condition;
    /* Shown in Details instead of the name made from `name` (signed_by is shown
       "Signed By"), or NULL. Unreal: DisplayName. */
    const char* display_name;
} Ps2Field;

/* A field's value: `number` for floats and ints, `boolean`, `text`, or for
   PS2_OBJECT `entity` (0 for none; set_field also gives the object's name in
   `text`); for an array, its `count` elements at `items`, each a value of the
   element's kind (what get_field gives stays valid until the class's next call). */
typedef struct Ps2Value {
    double number;
    bool boolean;
    const char* text;
    const struct Ps2Value* items;
    uint32_t count;
    Ps2Entity entity;
} Ps2Value;

typedef struct Ps2Api Ps2Api;

typedef struct Ps2Context {
    const Ps2Api* api;
    void* inner;
} Ps2Context;

/* The engine's functions, as `group_function` after the groups C++ actors
   have as members (input, world, tags...). The first argument is always the
   context's `inner`. */
struct Ps2Api {
    uint32_t version;
    /* This actor's object. */
    Ps2Entity (*self_entity)(void*);

    float (*world_delta_seconds)(void*);
    /* Seconds since play started. */
    float (*world_time_seconds)(void*);
    Ps2Entity (*world_find)(void*, const char* name);
    Ps2Entity (*world_player_pawn)(void*);
    void (*world_despawn)(void*, Ps2Entity what);
    /* Puts up to `max` objects with the tag in `out`, in the Outliner's order;
       returns how many there are in all. "Item.Key" matches Item.Key.Red too. */
    uint32_t (*world_all_with_tag)(void*, const char* tag, Ps2Entity* out, uint32_t max);
    /* Adds the object until play stops; its class's on_begin runs next frame.
       0 if its class isn't known. */
    Ps2Entity (*world_spawn)(void*, const Ps2LevelObjectData* data);
    /* Adds the objects of the prefab file `path` (in assets/) with its middle
       at `at` and puts them in `out`, if there are no more than `max`; returns
       how many it made (0 if the file can't be read). With more than `max` it
       makes none and returns how many there are, to ask again with more room. */
    uint32_t (*world_spawn_prefab)(void*, const char* path, Ps2Transform at, Ps2Entity* out, uint32_t max);

    bool (*input_is_down)(void*, const char* key);
    bool (*input_just_pressed)(void*, const char* key);
    /* PS2_INPUT_MODE_*; another number is left alone. Keys held count as up
       until pressed again. Unreal: SetInputMode. */
    void (*input_set_mode)(void*, uint32_t mode);
    uint32_t (*input_mode)(void*);
    /* While the mouse is free for widgets. Unreal: bShowMouseCursor. */
    void (*input_set_mouse_cursor_visible)(void*, bool visible);
    bool (*input_is_mouse_cursor_visible)(void*);
    /* Held keys and mouse buttons count as up until pressed again. Unreal:
       FlushPressedKeys. */
    void (*input_release_held_keys)(void*);
    /* Input actions and mapping contexts (Unreal: Enhanced Input). Binds the key
       (by name, or "MouseLeft", "MouseRight", "MouseMiddle") to the action in
       the context, giving `value` while held; false for a key it doesn't know.
       Unreal: UInputMappingContext::MapKey. */
    bool (*input_bind_key)(void*, const char* context, const char* action, const char* key, Ps2Vec3 value);
    /* False if it wasn't bound. Unreal: UnmapKey. */
    bool (*input_unbind_key)(void*, const char* context, const char* action, const char* key);
    /* Unreal: UnmapAllKeysFromAction. */
    void (*input_unbind_action)(void*, const char* context, const char* action);
    /* On, with a priority: its keys aren't lower ones'. With ignore_held_keys,
       a key held now counts in it once pressed again. Unreal: AddMappingContext
       with bIgnoreAllPressedKeysUntilRelease. */
    void (*input_add_context)(void*, const char* context, int32_t priority, bool ignore_held_keys);
    /* Unreal: RemoveMappingContext. */
    void (*input_remove_context)(void*, const char* context);
    /* Unreal: HasMappingContext. */
    bool (*input_has_context)(void*, const char* context);
    /* The held keys' values added up. Unreal: GetActionValue. */
    void (*input_action_value)(void*, const char* action, Ps2Vec3* out);
    /* Every frame it's held; the frame it went down; the frame it went up.
       Unreal: ETriggerEvent Triggered, Started, Completed. */
    bool (*input_is_action_down)(void*, const char* action);
    bool (*input_action_started)(void*, const char* action);
    bool (*input_action_completed)(void*, const char* action);
    /* The keys bound to it in the contexts that are on, highest priority
       first: how many, and key number `index`'s name into `out` (as tags_at).
       Unreal: QueryKeysMappedToAction. */
    uint32_t (*input_key_count_for_action)(void*, const char* action);
    uint32_t (*input_key_for_action)(void*, const char* action, uint32_t index, char* out, uint32_t size);
    /* What the key gives the action in the context while held (the value it
       was bound with) into `out`; false if it isn't bound there. Unreal: the
       key mapping's modifiers (UInputMappingContext::GetMappings). */
    bool (*input_binding_value)(void*, const char* context, const char* action, const char* key, Ps2Vec3* out);
    /* Takes the mouse for the game or frees it (the cursor shows), at once; only
       in PS2_INPUT_MODE_GAME. Unreal: FViewport::CaptureMouse, HasMouseCapture. */
    void (*input_set_mouse_captured)(void*, bool captured);
    bool (*input_is_mouse_captured)(void*);
    /* The keys and mouse buttons that went down this frame, keys first, also in
       PS2_INPUT_MODE_WIDGETS (none while a text box has the keys): how many, and
       key number `index`'s name into `out` (as tags_at). Unreal: a focused
       widget's NativeOnKeyDown, BindKey(EKeys::AnyKey). */
    uint32_t (*input_key_count_just_pressed)(void*);
    uint32_t (*input_key_just_pressed)(void*, uint32_t index, char* out, uint32_t size);

    void (*events_send)(void*, Ps2Entity to, const char* name);

    Ps2Entity (*sound_play)(void*, const char* sound);
    void (*sound_start)(void*, Ps2Entity object);
    void (*sound_fade_out)(void*, Ps2Entity what, float seconds);
    /* The voice, 0 if it doesn't play (no sound, a shape, curve or place it
       doesn't know, PS2_SOUND_ON an object that's gone or removed until Stop). */
    Ps2Entity (*sound_play_with)(void*, const Ps2SoundSource* sound, Ps2SoundPlace place);

    /* Widgets made from code. A new root over the player's view. */
    Ps2Entity (*widgets_create_on_screen)(void*, int32_t z_order);
    /* A new element (PS2_WIDGET_*) in `parent`, last; 0 if it can't hold one. */
    Ps2Entity (*widgets_add)(void*, Ps2Entity parent, uint32_t type, const char* name);
    void (*widgets_remove)(void*, Ps2Entity element);
    /* `under` itself or the first element in it called `name`; 0 if none. */
    Ps2Entity (*widgets_find)(void*, Ps2Entity under, const char* name);
    void (*widgets_set_text)(void*, Ps2Entity element, const char* text);
    void (*widgets_set_visible)(void*, Ps2Entity element, bool visible);
    void (*widgets_set_colour)(void*, Ps2Entity element, Ps2Colour colour);
    void (*widgets_set_image)(void*, Ps2Entity element, const char* image);
    void (*widgets_set_progress)(void*, Ps2Entity element, float value);
    /* PS2_ANCHOR_*. */
    void (*widgets_set_anchor)(void*, Ps2Entity element, uint32_t anchor);
    /* Design pixels (of a 480-line picture; on a panel, its own pixels). */
    void (*widgets_set_position)(void*, Ps2Entity element, float x, float y);
    /* 0 for as big as what it holds. */
    void (*widgets_set_size)(void*, Ps2Entity element, float width, float height);
    /* PS2_ALIGN_*. */
    void (*widgets_set_alignment)(void*, Ps2Entity element, uint32_t across, uint32_t down);
    void (*widgets_set_padding)(void*, Ps2Entity element, float left, float top, float right, float bottom);
    void (*widgets_set_gap)(void*, Ps2Entity element, float across, float down);
    void (*widgets_set_columns)(void*, Ps2Entity element, uint32_t columns);
    /* A font file in assets/ ("" for the engine's own), its size (0 keeps it). */
    void (*widgets_set_font)(void*, Ps2Entity element, const char* font, float size);
    /* Alpha 0 takes it away. */
    void (*widgets_set_shadow)(void*, Ps2Entity element, float x, float y, Ps2Colour colour);
    /* The class's on_clicked gets the button each time it's clicked; false if
       it isn't a button. */
    bool (*widgets_on_clicked)(void*, Ps2Entity button);
    /* A new root on a Panel placed in the level, in its own pixels; 0 if it isn't one. */
    Ps2Entity (*widgets_create_on_panel)(void*, Ps2Entity panel);
    /* A new root over a placed Security Camera's picture; 0 if it isn't one. */
    Ps2Entity (*widgets_create_on_camera)(void*, Ps2Entity camera);
    /* The pointer for panels along the line, this frame, leaving out this actor
       and `ignore`; the Panel it's on, 0 if none. */
    Ps2Entity (*widgets_aim_pointer)(void*, Ps2Vec3 start, Ps2Vec3 end, const Ps2Entity* ignore,
                                     uint32_t ignore_count);
    /* Its button down and up, like the mouse's left button. */
    void (*widgets_press_pointer)(void*);
    void (*widgets_release_pointer)(void*);
    /* An edge round a text's letters, size design pixels thick; 0 or alpha 0 takes it away. */
    void (*widgets_set_outline)(void*, Ps2Entity element, float size, Ps2Colour colour);
    /* The edge of a box, button, check box or text box. */
    void (*widgets_set_edge)(void*, Ps2Entity element, float width, Ps2Colour colour);
    void (*widgets_set_corners)(void*, Ps2Entity element, float radius);
    void (*widgets_set_button_colours)(void*, Ps2Entity button, Ps2Colour normal, Ps2Colour hovered,
                                       Ps2Colour pressed);
    void (*widgets_set_checked)(void*, Ps2Entity check_box, bool checked);
    bool (*widgets_is_checked)(void*, Ps2Entity check_box);
    /* Whether the mouse is over the element (its box, shown, on its widget's
       picture). Unreal: UWidget::IsHovered. */
    bool (*widgets_is_hovered)(void*, Ps2Entity element);
    void (*widgets_set_value)(void*, Ps2Entity slider, float value);
    /* A slider's value or a progress bar's; 0 for anything else. */
    float (*widgets_value)(void*, Ps2Entity element);
    void (*widgets_set_range)(void*, Ps2Entity slider, float min, float max, float step);
    void (*widgets_set_hint)(void*, Ps2Entity text_box, const char* hint);
    void (*widgets_set_max_length)(void*, Ps2Entity text_box, uint32_t letters);
    /* Copies a text's or text box's writing into out (size bytes with the NUL),
       cut if it doesn't fit; gives its whole length in bytes without the NUL.
       A cut may split a UTF-8 letter: if the length is size or more, call again
       with a buffer of length + 1. */
    uint32_t (*widgets_text)(void*, Ps2Entity element, char* out, uint32_t size);
    /* The class's on_changed gets the control's changes of kind `what`
       (PS2_CHANGED_* or PS2_COMMITTED_TEXT); false if it isn't that kind's
       control (a check box for PS2_CHANGED_CHECKED, a slider for _VALUE, a text
       box for _TEXT and PS2_COMMITTED_TEXT). */
    bool (*widgets_on_changed)(void*, Ps2Entity control, uint32_t what);
    void (*widgets_set_opacity)(void*, Ps2Entity element, float opacity);
    void (*widgets_set_translation)(void*, Ps2Entity element, float x, float y);
    void (*widgets_play_blink)(void*, Ps2Entity element, float every, float shown);
    /* PS2_EASE_*. */
    void (*widgets_play_fade)(void*, Ps2Entity element, float from, float to, float seconds, uint32_t ease);
    void (*widgets_play_move)(void*, Ps2Entity element, float from_x, float from_y, float to_x, float to_y,
                              float seconds, uint32_t ease);
    void (*widgets_stop_animations)(void*, Ps2Entity element);
    bool (*widgets_is_animating)(void*, Ps2Entity element);

    /* Fills `out` (may be NULL); false if the object is gone. */
    bool (*transform_get_of)(void*, Ps2Entity of, Ps2Transform* out);
    bool (*transform_set_of)(void*, Ps2Entity of, Ps2Transform transform);
    float (*transform_distance_to)(void*, Ps2Entity to);
    /* The box its meshes fill; fills `out` (may be NULL), false if it has none. */
    bool (*transform_bounds_of)(void*, Ps2Entity of, Ps2Bounds* out);
    /* Moves and turns `child` with `parent`, `offset` from it, until detached
       or play stops. */
    void (*transform_attach)(void*, Ps2Entity child, Ps2Entity parent, Ps2Transform offset);
    void (*transform_detach)(void*, Ps2Entity child);
    /* Lets an attached `child` catch up with its place: each speed is the share
       of the way it closes a second (1 - e^(-speed * seconds)); 0 keeps it in
       its place at once (the default). Until play stops. Unreal:
       USpringArmComponent::CameraLagSpeed, CameraRotationLagSpeed. */
    void (*transform_set_attach_lag)(void*, Ps2Entity child, float location_speed, float rotation_speed);

    /* Tags: "Item.Key" matches Item.Key.Red too. */
    bool (*tags_has)(void*, Ps2Entity of, const char* tag);
    uint32_t (*tags_count)(void*, Ps2Entity of);
    /* Copies tag `index` into `out` (`size` bytes with the NUL), cut if it doesn't
       fit; returns its whole length without the NUL, 0 if there's none. */
    uint32_t (*tags_at)(void*, Ps2Entity of, uint32_t index, char* out, uint32_t size);
    /* Until play stops. */
    void (*tags_add)(void*, Ps2Entity of, const char* tag);
    void (*tags_remove)(void*, Ps2Entity of, const char* tag);

    /* The solid objects in a box, leaving out this actor and `ignore_count`
       objects at `ignore`, nearest first; puts up to `max` in `out` and returns
       how many there are in all. */
    uint32_t (*physics_overlap_box)(void*, Ps2Vec3 center, Ps2Vec3 half_size, Ps2Quat rotation,
                                    const Ps2Entity* ignore, uint32_t ignore_count, Ps2Entity* out,
                                    uint32_t max);
    /* Not colliding: walked through and missed by rays, until play stops. */
    void (*physics_set_collision_enabled)(void*, Ps2Entity of, bool enabled);
    /* The first solid thing on the line from `start` to `end`, leaving out this
       actor and `ignore_count` objects at `ignore`; fills `out` (may be NULL)
       and returns true if it hit. Unreal: LineTraceSingleByChannel. */
    bool (*physics_cast_ray)(void*, Ps2Vec3 start, Ps2Vec3 end, const Ps2Entity* ignore,
                             uint32_t ignore_count, Ps2Hit* out);
    /* Gives `of` a collision volume, or changes its one, until play stops; an
       unknown shape is left alone. Unreal: adding a UBoxComponent. */
    void (*physics_set_volume)(void*, Ps2Entity of, const Ps2Volume* volume);
    /* Unreal: DestroyComponent. */
    void (*physics_remove_volume)(void*, Ps2Entity of);
    /* What is in the volume of `of`, in the order it came in; puts up to `max`
       in `out` and returns how many there are in all. Unreal: GetOverlappingActors. */
    uint32_t (*physics_overlapping_of)(void*, Ps2Entity of, Ps2Entity* out, uint32_t max);
    /* `other` is in the volume of `of`. Unreal: IsOverlappingActor. */
    bool (*physics_is_overlapping_of)(void*, Ps2Entity of, Ps2Entity other);

    /* Where the player's view is and the way it faces. */
    Ps2Transform (*camera_view_point)(void*);
    /* The player's camera, to attach things to; 0 if there's none. */
    Ps2Entity (*camera_object)(void*);
    /* The root of the arm the view is on, to attach things to: at the player's
       eyes, turned where they look, in first and third person; 0 if there's no
       player. Unreal: the character's USpringArmComponent itself. */
    Ps2Entity (*camera_arm_object)(void*);
    /* How far behind the player's eyes the view is, in metres: 0 is first
       person; below 0 counts as 0. Unreal: USpringArmComponent::TargetArmLength. */
    void (*camera_set_arm_length)(void*, float metres);
    float (*camera_arm_length)(void*);
    /* How far down and up the player can look, in radians (down below 0),
       within straight down and up; where they look now is brought within.
       -89.9 to 89.9 degrees unless set. Unreal: APlayerCameraManager::ViewPitchMin,
       ViewPitchMax. */
    void (*camera_set_view_pitch_limits)(void*, float min, float max);
    float (*camera_view_pitch_min)(void*);
    float (*camera_view_pitch_max)(void*);

    /* Lights. Gives `of` a spot light drawn per pixel, along its -Z, until play
       stops (one is drawn at a time); false if it's gone or already a light.
       Unreal: AddComponentByClass with a USpotLightComponent. */
    bool (*light_add_spot_light)(void*, Ps2Entity of);
    /* The setters last until play stops and give false if `of` isn't a light.
       Off or on again, keeping its settings. Unreal: SetVisibility. */
    bool (*light_set_visible)(void*, Ps2Entity of, bool visible);
    bool (*light_is_visible)(void*, Ps2Entity of);
    /* 0 or more; the getter gives 0 if it isn't a light. Unreal: SetIntensity. */
    bool (*light_set_intensity)(void*, Ps2Entity of, float intensity);
    float (*light_intensity)(void*, Ps2Entity of);
    /* Alpha left out; the getter gives transparent black if it isn't a light.
       Unreal: SetLightColor. */
    bool (*light_set_colour)(void*, Ps2Entity of, Ps2Colour colour);
    Ps2Colour (*light_colour)(void*, Ps2Entity of);
    /* Metres it reaches, 0.01 or more. Unreal: SetAttenuationRadius. */
    bool (*light_set_range)(void*, Ps2Entity of, float metres);
    float (*light_range)(void*, Ps2Entity of);
    /* A spot light's degrees from its middle to its edge, 0 to 89; false and 0
       for any other light. Unreal: SetOuterConeAngle. */
    bool (*light_set_cone_angle)(void*, Ps2Entity of, float degrees);
    float (*light_cone_angle)(void*, Ps2Entity of);

    /* How surfaces are drawn (0 lit, 1 unlit, 2 wireframe, 3 lit wireframe,
       4 lighting only, 5 light complexity, 6 collision, 7 vertex colours,
       8 baked lighting), until play stops; an unknown one is left alone. */
    void (*screen_set_draw_mode)(void*, uint32_t mode);
    uint32_t (*screen_draw_mode)(void*);
    /* Whether 0 fog, 1 the sky or 2 particles are drawn, until play stops. */
    void (*screen_set_show_flag)(void*, uint32_t flag, bool on);
    bool (*screen_show_flag)(void*, uint32_t flag);
    /* A shader file in the game's assets run over a camera's picture (the
       player's view or a placed Camera), mixed in by weight 0 to 1. */
    bool (*screen_add_effect)(void*, Ps2Entity camera, const char* shader, float weight);
    bool (*screen_remove_effect)(void*, Ps2Entity camera, const char* shader);
    /* An f32 in the shader's Settings struct. */
    bool (*screen_set_effect_value)(void*, Ps2Entity camera, const char* shader, const char* name, float value);
    float (*screen_effect_value)(void*, Ps2Entity camera, const char* shader, const char* name);
    /* A vec2<f32> to vec4<f32> in the shader's Settings struct (as many numbers
       as it has); one marked // colour takes r, g, b, a as a colour picker
       shows them (sRGB). */
    bool (*screen_set_effect_vector)(void*, Ps2Entity camera, const char* shader, const char* name, Ps2Vec4 value);
    Ps2Vec4 (*screen_effect_vector)(void*, Ps2Entity camera, const char* shader, const char* name);

    /* 0 info, 1 warning, 2 error; with the actor's name. */
    void (*log_write)(void*, uint32_t level, const char* message);

    /* This frame only: adds `direction` times `scale` to what the pawn walks
       (1 is full speed). Unreal: AddMovementInput. */
    void (*motion_add_input)(void*, Ps2Vec3 direction, float scale);
    /* Where this pawn looks: its yaw, then its pitch; identity if it isn't a
       pawn. Unreal: GetControlRotation. */
    Ps2Quat (*motion_control_rotation)(void*);
    /* Turns where this pawn looks right (above 0) or left by `radians`.
       Unreal: AddControllerYawInput (degrees there). */
    void (*motion_add_yaw_input)(void*, float radians);
    /* Turns it up (above 0) or down, within the player's view pitch limits.
       Unreal: AddControllerPitchInput. */
    void (*motion_add_pitch_input)(void*, float radians);
    /* Sends this character to a place, until within `within` metres across;
       returns PS2_MOVE_FAILED, PS2_MOVE_AT_GOAL or PS2_MOVE_DONE, and the class's
       on_move_done says how it ended. Unreal: MoveToLocation. */
    uint32_t (*nav_move_to)(void*, Ps2Vec3 place, float within);
    /* The same toward an object, following it. Unreal: MoveToActor. */
    uint32_t (*nav_move_to_object)(void*, Ps2Entity goal, float within);
    /* Ends the move under way (on_move_done with PS2_MOVE_STOPPED). Unreal: StopMovement. */
    void (*nav_stop)(void*);
    /* A character's walking speed, metres per second; 0 if `of` isn't one.
       Unreal: GetCharacterMovement()->MaxWalkSpeed. */
    float (*movement_max_walk_speed_of)(void*, Ps2Entity of);
    /* Returns false if `of` isn't a character. */
    bool (*movement_set_max_walk_speed_of)(void*, Ps2Entity of, float speed);
    /* Jumps in this frame's movement if it stands on something. Unreal: ACharacter::Jump. */
    void (*movement_jump)(void*);
    /* Takes back a jump not made yet. Unreal: ACharacter::StopJumping. */
    void (*movement_stop_jumping)(void*);
    /* Turns to face the way it walks, or else the way it looks. Unreal:
       bOrientRotationToMovement (bUseControllerRotationYaw when off). */
    void (*movement_set_orient_to_movement)(void*, bool on);
    bool (*movement_orient_to_movement)(void*);
    /* Nothing solid between this pawn's eyes and `target` (its eyes, or else its
       middle), leaving out the two; false if it's gone. Unreal: LineOfSightTo. */
    bool (*sight_has_line_to)(void*, Ps2Entity target);
    /* The same from `from`, such as a camera. Unreal: LineOfSightTo's ViewPoint. */
    bool (*sight_has_line_from)(void*, Ps2Vec3 from, Ps2Entity target);
    /* A 3D camera drew the object in the last `within` seconds; false if it's
       gone. Unreal: WasRecentlyRendered(Tolerance). */
    bool (*rendering_was_drawn_of)(void*, Ps2Entity of, float within);

    /* A timer of this actor: the class's on_timer gets the handle returned here
       once, `seconds` from now (0 or less: next frame). 0 if none was set.
       Unreal: FTimerManager::SetTimer. */
    uint64_t (*timers_after)(void*, float seconds);
    /* The same every `seconds` until cancelled; 0 for 0 seconds or less. */
    uint64_t (*timers_every)(void*, float seconds);
    /* Unreal: ClearTimer. */
    void (*timers_cancel)(void*, uint64_t timer);
    /* It will still be called. Unreal: IsTimerActive. */
    bool (*timers_is_active)(void*, uint64_t timer);
    /* Seconds until it's called; -1 if it isn't active. Unreal: GetTimerRemaining. */
    float (*timers_remaining)(void*, uint64_t timer);

    /* The player's screen settings (Unreal: UGameUserSettings). The setters
       choose; nothing is used until settings_apply, which also saves them in the
       player's file. The getters give what's chosen. */
    /* Pixels: a window's inside, or the monitor's mode in full screen.
       Unreal: SetScreenResolution. */
    void (*settings_set_screen_resolution)(void*, Ps2UVec2 size);
    Ps2UVec2 (*settings_screen_resolution)(void*);
    /* The main monitor's own; 0 x 0 if there's no screen. Unreal: GetDesktopResolution. */
    Ps2UVec2 (*settings_desktop_resolution)(void*);
    /* Puts up to `max` sizes the main monitor can be switched to in `out`,
       smallest first; returns how many there are in all. Unreal:
       GetSupportedFullscreenResolutions. */
    uint32_t (*settings_supported_resolutions)(void*, Ps2UVec2* out, uint32_t max);
    /* PS2_WINDOWED, PS2_BORDERLESS or PS2_FULLSCREEN; another is left alone.
       Unreal: SetFullscreenMode. */
    void (*settings_set_window_mode)(void*, uint32_t mode);
    uint32_t (*settings_window_mode)(void*);
    /* Frames a second at most; 0 for no limit. Unreal: SetFrameRateLimit. */
    void (*settings_set_frame_rate_limit)(void*, float fps);
    float (*settings_frame_rate_limit)(void*);
    /* Unreal: SetVSyncEnabled. */
    void (*settings_set_vsync_enabled)(void*, bool on);
    bool (*settings_vsync_enabled)(void*);
    /* The 3D picture's share of the screen's size, 0.1 to 1. Unreal:
       SetResolutionScaleNormalized. */
    void (*settings_set_render_scale)(void*, float scale);
    float (*settings_render_scale)(void*);
    /* Uses what's chosen and saves it. Unreal: ApplySettings. */
    void (*settings_apply)(void*);
    /* Saves what's chosen without using it; false if it couldn't be written.
       Unreal: SaveSettings. */
    bool (*settings_save)(void*);
    /* Chooses the project's defaults again. Unreal: SetToDefaults. */
    void (*settings_reset_to_defaults)(void*);
};

typedef struct Ps2Class {
    const char* name;
    const Ps2Field* fields;
    uint32_t field_count;
    bool ticks;
    /* What the class is built on: "Pawn", "Character" (walks, collides, climbs
       steps), or NULL for a plain actor. */
    const char* base;
    void* (*create)(void);
    void (*destroy)(void* object);
    void (*get_field)(void* object, uint32_t index, Ps2Value* out);
    void (*set_field)(void* object, uint32_t index, const Ps2Value* value);
    void (*on_begin)(void* object, Ps2Context* ctx);
    void (*on_tick)(void* object, Ps2Context* ctx, float dt);
    void (*on_event)(void* object, Ps2Context* ctx, const char* name, Ps2Entity from);
    void (*on_end)(void* object, Ps2Context* ctx);
    /* A move from nav_move_to ended: PS2_MOVE_ARRIVED, _BLOCKED or _STOPPED. */
    void (*on_move_done)(void* object, Ps2Context* ctx, uint32_t how);
    /* One of its timers ran out: the handle timers_after or timers_every gave. */
    void (*on_timer)(void* object, Ps2Context* ctx, uint64_t timer);
    /* Something came into its object's collision volume, or left it. */
    void (*on_overlap_begin)(void* object, Ps2Context* ctx, Ps2Entity other);
    void (*on_overlap_end)(void* object, Ps2Context* ctx, Ps2Entity other);
    /* A button it called widgets_on_clicked for was clicked. */
    void (*on_clicked)(void* object, Ps2Context* ctx, Ps2Entity button);
    /* The player changed a control it called widgets_on_changed for: what
       (PS2_CHANGED_* or PS2_COMMITTED_TEXT), the number (1 or 0 for ticked, a
       slider's value), the writing (empty for the first two) and, for
       PS2_COMMITTED_TEXT, how (PS2_TEXT_COMMIT_*; else 0). */
    void (*on_changed)(void* object, Ps2Context* ctx, Ps2Entity control, uint32_t what, float number,
                       const char* text, uint32_t how);
} Ps2Class;

#ifdef __cplusplus
}
#endif

#endif
