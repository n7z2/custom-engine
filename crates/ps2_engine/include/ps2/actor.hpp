// Game code in C++: actor classes, in the style of Unreal. Guide: docs/manual/Cpp.md.
//
// A class derives from ps2::Actor, overrides the callbacks it needs, and lists
// the fields the editor shows:
//
//     class Lamp : public ps2::Actor {
//     public:
//         float brightness = 1.0f;
//         static void fields(ps2::Fields<Lamp>& f) { f.add("brightness", &Lamp::brightness); }
//         void tick(ps2::Context& ctx) override { ... }
//     };
//
// and the game lists its classes once, in one .cpp file:
//
//     PS2_GAME_CLASSES(PS2_CLASS(Lamp), PS2_CLASS(Door))
//
// The functions have the same names as the Rust ones in docs/manual.
#pragma once

#include <cmath>
#include <cstdint>
#include <exception>
#include <optional>
#include <string>
#include <type_traits>
#include <vector>

#include "engine.h"

namespace ps2 {

// --- Maths -------------------------------------------------------------------

struct Vec3 {
    float x = 0, y = 0, z = 0;

    constexpr Vec3() = default;
    constexpr Vec3(float x, float y, float z) : x(x), y(y), z(z) {}

    constexpr Vec3 operator+(Vec3 o) const { return {x + o.x, y + o.y, z + o.z}; }
    constexpr Vec3 operator-(Vec3 o) const { return {x - o.x, y - o.y, z - o.z}; }
    constexpr Vec3 operator-() const { return {-x, -y, -z}; }
    constexpr Vec3 operator*(float s) const { return {x * s, y * s, z * s}; }
    constexpr Vec3 operator/(float s) const { return {x / s, y / s, z / s}; }
    Vec3& operator+=(Vec3 o) { return *this = *this + o; }
    Vec3& operator-=(Vec3 o) { return *this = *this - o; }
    constexpr bool operator==(Vec3 o) const { return x == o.x && y == o.y && z == o.z; }
    constexpr bool operator!=(Vec3 o) const { return !(*this == o); }

    constexpr float dot(Vec3 o) const { return x * o.x + y * o.y + z * o.z; }
    constexpr Vec3 cross(Vec3 o) const {
        return {y * o.z - z * o.y, z * o.x - x * o.z, x * o.y - y * o.x};
    }
    float length() const { return std::sqrt(dot(*this)); }
    float distance(Vec3 o) const { return (*this - o).length(); }
    /// Length 1, or zero if it was zero.
    Vec3 normalized() const {
        float l = length();
        return l > 0 ? *this / l : Vec3{};
    }

    static constexpr Vec3 zero() { return {0, 0, 0}; }
    static constexpr Vec3 one() { return {1, 1, 1}; }
    /// Right, up, and backwards (forward is -z), as in Bevy.
    static constexpr Vec3 unit_x() { return {1, 0, 0}; }
    static constexpr Vec3 unit_y() { return {0, 1, 0}; }
    static constexpr Vec3 unit_z() { return {0, 0, 1}; }
};

inline constexpr Vec3 operator*(float s, Vec3 v) { return v * s; }

inline constexpr float radians(float degrees) { return degrees * 0.017453292519943295f; }
inline constexpr float degrees(float radians) { return radians * 57.29577951308232f; }

/// A rotation.
struct Quat {
    float x = 0, y = 0, z = 0, w = 1;

    static constexpr Quat identity() { return {}; }
    /// Turned around an axis of length 1.
    static Quat from_axis_angle(Vec3 axis, float radians) {
        float s = std::sin(radians / 2);
        return {axis.x * s, axis.y * s, axis.z * s, std::cos(radians / 2)};
    }
    static Quat from_rotation_x(float radians) { return from_axis_angle(Vec3::unit_x(), radians); }
    static Quat from_rotation_y(float radians) { return from_axis_angle(Vec3::unit_y(), radians); }
    static Quat from_rotation_z(float radians) { return from_axis_angle(Vec3::unit_z(), radians); }

    /// The opposite turn.
    constexpr Quat inverse() const { return {-x, -y, -z, w}; }

    /// This turn after `o`.
    constexpr Quat operator*(Quat o) const {
        return {
            w * o.x + x * o.w + y * o.z - z * o.y,
            w * o.y - x * o.z + y * o.w + z * o.x,
            w * o.z + x * o.y - y * o.x + z * o.w,
            w * o.w - x * o.x - y * o.y - z * o.z,
        };
    }
    /// A point turned.
    constexpr Vec3 operator*(Vec3 v) const {
        Vec3 q{x, y, z};
        Vec3 t = q.cross(v) * 2.0f;
        return v + t * w + q.cross(t);
    }
};

struct Transform {
    Vec3 translation;
    Quat rotation;
    Vec3 scale = Vec3::one();

    /// The way it faces (-z turned).
    Vec3 forward() const { return rotation * -Vec3::unit_z(); }
};

// --- Objects -----------------------------------------------------------------

/// An object in the level. False if there is none.
class Entity {
public:
    constexpr Entity() = default;
    constexpr explicit Entity(Ps2Entity bits) : bits_(bits) {}
    constexpr explicit operator bool() const { return bits_ != 0; }
    constexpr bool operator==(Entity o) const { return bits_ == o.bits_; }
    constexpr bool operator!=(Entity o) const { return bits_ != o.bits_; }
    constexpr Ps2Entity bits() const { return bits_; }

private:
    Ps2Entity bits_ = 0;
};

namespace detail {
inline Ps2Vec3 c(Vec3 v) { return {v.x, v.y, v.z}; }
inline Vec3 cpp(Ps2Vec3 v) { return {v.x, v.y, v.z}; }
inline Ps2Transform c(const Transform& t) {
    return {c(t.translation), {t.rotation.x, t.rotation.y, t.rotation.z, t.rotation.w}, c(t.scale)};
}
inline Transform cpp(const Ps2Transform& t) {
    return {cpp(t.translation), {t.rotation.x, t.rotation.y, t.rotation.z, t.rotation.w}, cpp(t.scale)};
}
}  // namespace detail

/// What a ray hit: Context::ray, Context::look_ray.
struct Hit {
    /// The level object hit, its root as in the Outliner. Its tags: has_tag.
    Entity object;
    /// Where the ray hit it.
    Vec3 point;
    /// The way the surface it hit faces, length 1.
    Vec3 normal;
    /// How far from the start of the ray.
    float distance = 0;
};

/// A box lined up with the world's axes: Context::bounds_of.
struct Bounds {
    Vec3 center;
    /// From the center to a side along each axis: half the size.
    Vec3 half_size;
};

/// Where show_widget shows a widget.
enum class WidgetSpace : uint32_t {
    /// Over the player's view.
    Screen = PS2_SCREEN,
};

/// How surfaces are drawn (Unreal: view modes).
enum class DrawMode : uint32_t {
    Lit = 0,
    Unlit = 1,
    Wireframe = 2,
    LitWireframe = 3,
    LightingOnly = 4,
    LightComplexity = 5,
    Collision = 6,
    VertexColors = 7,
    BakedLighting = 8,
};

/// What set_show_flag turns on and off (Unreal: show flags).
enum class ShowFlag : uint32_t {
    Fog = 0,
    Sky = 1,
    Particles = 2,
};

/// What an actor can do: itself, the player, other objects. Only valid during
/// the callback it was given to.
class Context {
public:
    explicit Context(Ps2Context* ctx) : api_(ctx->api), inner_(ctx->inner) {}

    /// This actor.
    Entity entity() const { return Entity(api_->entity(inner_)); }
    /// Seconds since the last frame.
    float dt() const { return api_->dt(inner_); }
    /// Seconds since the program started.
    float time() const { return api_->time(inner_); }
    /// Keys by the name printed on them: "E", "1", "Space", "Shift", "F1", "Up".
    bool key_pressed(const char* key) const { return api_->key_pressed(inner_, key); }
    bool key_just_pressed(const char* key) const { return api_->key_just_pressed(inner_, key); }

    // Events
    /// Calls `on_event` of another actor, next frame.
    void send(Entity to, const std::string& event) { api_->send(inner_, to.bits(), event.c_str()); }
    /// Calls this actor's own `on_event` in `seconds`.
    void after(float seconds, const std::string& event) { api_->after(inner_, seconds, event.c_str()); }

    // Sound
    /// Plays a sound file or folder once, at this actor. Nothing if empty.
    Entity play_sound(const std::string& sound) { return Entity(api_->play_sound(inner_, sound.c_str())); }
    /// Starts a sound placed in the level.
    void start_sound(Entity object) { api_->start_sound(inner_, object.bits()); }
    /// Fades out a voice, or everything that comes from an object.
    void stop_sound(Entity what, float seconds) { api_->stop_sound(inner_, what.bits(), seconds); }

    // Widgets
    /// Shows a widget file from assets/ and gives its handle, until hide_widget
    /// or play stops. Later ones are in front.
    Entity show_widget(const std::string& widget, WidgetSpace space = WidgetSpace::Screen) {
        return Entity(api_->show_widget(inner_, widget.c_str(), static_cast<uint32_t>(space)));
    }
    /// Takes away a widget shown with show_widget.
    void hide_widget(Entity widget) { api_->hide_widget(inner_, widget.bits()); }
    /// Puts text in the widget's text parts named `part`.
    void set_text(Entity widget, const std::string& part, const std::string& text) {
        api_->set_widget_text(inner_, widget.bits(), part.c_str(), text.c_str());
    }

    // Position
    Transform transform() const { return detail::cpp(api_->transform(inner_)); }
    void set_transform(const Transform& t) { api_->set_transform(inner_, detail::c(t)); }
    Vec3 position() const { return transform().translation; }
    /// Another object's transform; nothing if it's gone.
    std::optional<Transform> transform_of(Entity of) const {
        Ps2Transform out{};
        if (!api_->transform_of(inner_, of.bits(), &out)) return std::nullopt;
        return detail::cpp(out);
    }
    /// False if it's gone.
    bool set_transform_of(Entity of, const Transform& t) {
        return api_->set_transform_of(inner_, of.bits(), detail::c(t));
    }
    std::optional<Vec3> position_of(Entity of) const {
        auto t = transform_of(of);
        if (!t) return std::nullopt;
        return t->translation;
    }
    /// Infinite if `to` is gone.
    float distance_to(Entity to) const { return api_->distance_to(inner_, to.bits()); }

    // Other objects
    /// The first level object with this name in the Outliner.
    Entity find(const std::string& name) { return Entity(api_->find(inner_, name.c_str())); }
    /// The character the player controls.
    Entity player() { return Entity(api_->player(inner_)); }
    /// Removes an object until play stops.
    void destroy(Entity what) { api_->destroy(inner_, what.bits()); }

    // Tags, set in the object's Details
    /// It has `tag`, or a tag under it: "Item.Key" is true for Item.Key.Red.
    bool has_tag(Entity of, const std::string& tag) const { return api_->has_tag(inner_, of.bits(), tag.c_str()); }
    uint32_t tag_count(Entity of) const { return api_->tag_count(inner_, of.bits()); }
    /// Tag number `index`, from 0 to tag_count - 1; empty if there's none.
    std::string tag_of(Entity of, uint32_t index) const {
        std::string tag(64, '\0');
        uint32_t length = api_->tag_of(inner_, of.bits(), index, tag.data(), static_cast<uint32_t>(tag.size()));
        if (length >= tag.size()) {
            tag.assign(length + 1, '\0');
            api_->tag_of(inner_, of.bits(), index, tag.data(), static_cast<uint32_t>(tag.size()));
        }
        tag.resize(length);
        return tag;
    }
    std::vector<std::string> tags_of(Entity of) const {
        std::vector<std::string> tags;
        for (uint32_t i = 0, n = tag_count(of); i < n; ++i) tags.push_back(tag_of(of, i));
        return tags;
    }
    /// The first object in the Outliner with `tag` (or one under it).
    Entity find_tagged(const std::string& tag) {
        Ps2Entity found = 0;
        api_->find_all_tagged(inner_, tag.c_str(), &found, 1);
        return Entity(found);
    }
    /// Every object with `tag` (or one under it), in the Outliner's order.
    std::vector<Entity> find_all_tagged(const std::string& tag) {
        std::vector<Ps2Entity> found(api_->find_all_tagged(inner_, tag.c_str(), nullptr, 0));
        found.resize(api_->find_all_tagged(inner_, tag.c_str(), found.data(), static_cast<uint32_t>(found.size())));
        return std::vector<Entity>(found.begin(), found.end());
    }

    /// Gives the object a tag until play stops: a door can be tagged "Open" while it is.
    void add_tag(Entity of, const std::string& tag) { api_->add_tag(inner_, of.bits(), tag.c_str()); }
    /// Takes that exact tag off the object until play stops.
    void remove_tag(Entity of, const std::string& tag) { api_->remove_tag(inner_, of.bits(), tag.c_str()); }

    // Rays and the view
    /// The first solid thing along a ray, up to `max` metres; this actor's own
    /// object and those in `ignore` are left out.
    std::optional<Hit> ray(Vec3 from, Vec3 direction, float max, const std::vector<Entity>& ignore = {}) {
        std::vector<Ps2Entity> bits;
        for (Entity e : ignore) bits.push_back(e.bits());
        Ps2Hit out{};
        if (!api_->ray(inner_, detail::c(from), detail::c(direction), max, bits.data(),
                       static_cast<uint32_t>(bits.size()), &out))
            return std::nullopt;
        return hit(out);
    }
    /// What the player looks at, up to `max` metres from their eyes. Leaves out the player.
    std::optional<Hit> look_ray(float max) {
        Ps2Hit out{};
        if (!api_->look_ray(inner_, max, &out)) return std::nullopt;
        return hit(out);
    }
    /// Where the player's view is and the way it faces (forward()).
    Transform view_transform() { return detail::cpp(api_->view_transform(inner_)); }
    /// Not solid: the player walks through it and rays miss it, until play stops.
    void set_solid(Entity of, bool solid) { api_->set_solid(inner_, of.bits(), solid); }

    // Attaching
    /// The player's camera, to attach things to: they stay put on screen.
    Entity view() { return Entity(api_->view(inner_)); }
    /// Moves and turns `child` with `parent`, `offset` from it in the parent's
    /// directions (-Z ahead), the same frame, until detach or play stops.
    void attach(Entity child, Entity parent, const Transform& offset = {}) {
        api_->attach(inner_, child.bits(), parent.bits(), detail::c(offset));
    }
    /// Lets go of it where it is now.
    void detach(Entity child) { api_->detach(inner_, child.bits()); }

    // Space
    /// The box its meshes fill in the world; nothing if it has none yet.
    std::optional<Bounds> bounds_of(Entity of) {
        Ps2Bounds out{};
        if (!api_->bounds_of(inner_, of.bits(), &out)) return std::nullopt;
        return Bounds{detail::cpp(out.center), detail::cpp(out.half_size)};
    }
    /// The solid objects in a box (half its size along each axis, turned by
    /// `rotation`), nearest first. Characters count; this actor's object and
    /// those in `ignore` are left out.
    std::vector<Entity> overlap_box(Vec3 center, Vec3 half_size, Quat rotation = {},
                                    const std::vector<Entity>& ignore = {}) {
        std::vector<Ps2Entity> left_out;
        for (Entity e : ignore) left_out.push_back(e.bits());
        Ps2Quat turn{rotation.x, rotation.y, rotation.z, rotation.w};
        auto ask = [&](Ps2Entity* out, uint32_t max) {
            return api_->overlap_box(inner_, detail::c(center), detail::c(half_size), turn, left_out.data(),
                                     static_cast<uint32_t>(left_out.size()), out, max);
        };
        std::vector<Ps2Entity> found(ask(nullptr, 0));
        found.resize(ask(found.data(), static_cast<uint32_t>(found.size())));
        return std::vector<Entity>(found.begin(), found.end());
    }

    // Screen
    /// How surfaces are drawn: lit, only their light, wireframe… until play stops.
    void set_draw_mode(DrawMode mode) { api_->set_draw_mode(inner_, static_cast<uint32_t>(mode)); }
    DrawMode draw_mode() const { return static_cast<DrawMode>(api_->draw_mode(inner_)); }
    /// Whether fog, the sky or particles are drawn, until play stops.
    void set_show_flag(ShowFlag flag, bool on) { api_->set_show_flag(inner_, static_cast<uint32_t>(flag), on); }
    bool show_flag(ShowFlag flag) const { return api_->show_flag(inner_, static_cast<uint32_t>(flag)); }

    // Characters
    /// Walks in a direction (length 1 = full speed) until told otherwise.
    void walk(Vec3 direction) { api_->walk(inner_, detail::c(direction)); }
    /// Walks straight at a point, and stops within `stop_at` metres of it.
    void walk_to(Vec3 point, float stop_at) { api_->walk_to(inner_, detail::c(point), stop_at); }
    /// Nothing solid between this actor's eyes and `target`'s.
    bool can_see(Entity target) { return api_->can_see(inner_, target.bits()); }
    /// It's in the player's view and nothing solid is in the way.
    bool seen_by_player() { return api_->seen_by_player(inner_); }
    /// A character's walking speed in metres per second; 0 if it isn't one.
    float walk_speed_of(Entity of) const { return api_->walk_speed_of(inner_, of.bits()); }
    bool set_walk_speed_of(Entity of, float speed) { return api_->set_walk_speed_of(inner_, of.bits(), speed); }

    // Messages in the log, with the actor's name.
    void log(const std::string& message) { api_->log(inner_, 0, message.c_str()); }
    void warn(const std::string& message) { api_->log(inner_, 1, message.c_str()); }
    void error(const std::string& message) { api_->log(inner_, 2, message.c_str()); }

private:
    static Hit hit(const Ps2Hit& h) {
        return {Entity(h.object), detail::cpp(h.point), detail::cpp(h.normal), h.distance};
    }

    const Ps2Api* api_;
    void* inner_;
};

/// A class of game object. Override what it needs.
class Actor {
public:
    /// What the engine adds to the object first; see ps2::Character.
    static constexpr const char* base = nullptr;

    virtual ~Actor() = default;
    /// Once, when play starts or the actor is spawned.
    virtual void begin_play(Context&) {}
    /// Every frame. Add `static constexpr bool ticks = false;` if unused.
    virtual void tick(Context&) {}
    /// Something sent it an event, or a timer from `after` ran out.
    virtual void on_event(Context&, const std::string& /*event*/, Entity /*from*/) {}
    /// When play stops or the actor is destroyed.
    virtual void end_play(Context&) {}
};

/// An actor that walks, collides and climbs steps, like Unreal's ACharacter:
/// `ctx.walk` and `ctx.walk_to` move it. Its walking speed and size are
/// set on the object.
class Character : public Actor {
public:
    static constexpr const char* base = "Character";
};

// --- Fields the editor shows -------------------------------------------------

template <class T>
class Fields {
public:
    void add(const char* name, float T::*m) { list_.push_back({name, PS2_FLOAT, m, nullptr, nullptr, nullptr}); }
    void add(const char* name, int T::*m) { list_.push_back({name, PS2_INT, nullptr, m, nullptr, nullptr}); }
    void add(const char* name, bool T::*m) { list_.push_back({name, PS2_BOOL, nullptr, nullptr, m, nullptr}); }
    void add(const char* name, std::string T::*m) {
        list_.push_back({name, PS2_TEXT, nullptr, nullptr, nullptr, m});
    }

    struct Member {
        const char* name;
        uint32_t kind;
        float T::*f;
        int T::*i;
        bool T::*b;
        std::string T::*s;
    };
    const std::vector<Member>& list() const { return list_; }

private:
    std::vector<Member> list_;
};

namespace detail {

template <class T, class = void>
struct has_fields : std::false_type {};
template <class T>
struct has_fields<T, std::void_t<decltype(T::fields(std::declval<Fields<T>&>()))>> : std::true_type {};

template <class T, class = void>
struct ticks : std::true_type {};
template <class T>
struct ticks<T, std::void_t<decltype(T::ticks)>> : std::bool_constant<T::ticks> {};

/// Runs a callback; a C++ exception is logged instead of crashing the engine.
template <class F>
void guarded(Ps2Context* ctx, F&& f) {
    try {
        f();
    } catch (const std::exception& e) {
        ctx->api->log(ctx->inner, 2, e.what());
    } catch (...) {
        ctx->api->log(ctx->inner, 2, "unknown C++ exception");
    }
}

template <class T>
struct Class {
    static const Fields<T>& fields() {
        static const Fields<T> f = [] {
            Fields<T> f;
            if constexpr (has_fields<T>::value) T::fields(f);
            return f;
        }();
        return f;
    }
    static const std::vector<Ps2Field>& c_fields() {
        static const std::vector<Ps2Field> list = [] {
            std::vector<Ps2Field> list;
            for (auto& m : fields().list()) list.push_back({m.name, m.kind});
            return list;
        }();
        return list;
    }
    static T& self(void* o) { return *static_cast<T*>(o); }

    static void* create() { return new T(); }
    static void destroy(void* o) { delete static_cast<T*>(o); }
    static void get_field(void* o, uint32_t i, Ps2Value* out) {
        auto& m = fields().list().at(i);
        switch (m.kind) {
            case PS2_FLOAT: out->number = self(o).*m.f; break;
            case PS2_INT: out->number = self(o).*m.i; break;
            case PS2_BOOL: out->boolean = self(o).*m.b; break;
            default: out->text = (self(o).*m.s).c_str(); break;
        }
    }
    static void set_field(void* o, uint32_t i, const Ps2Value* v) {
        auto& m = fields().list().at(i);
        switch (m.kind) {
            case PS2_FLOAT: self(o).*m.f = static_cast<float>(v->number); break;
            case PS2_INT: self(o).*m.i = static_cast<int>(std::lround(v->number)); break;
            case PS2_BOOL: self(o).*m.b = v->boolean; break;
            default: self(o).*m.s = v->text ? v->text : ""; break;
        }
    }
    static void begin_play(void* o, Ps2Context* c) {
        guarded(c, [&] { Context ctx(c); self(o).begin_play(ctx); });
    }
    static void tick(void* o, Ps2Context* c) {
        guarded(c, [&] { Context ctx(c); self(o).tick(ctx); });
    }
    static void on_event(void* o, Ps2Context* c, const char* event, Ps2Entity from) {
        guarded(c, [&] { Context ctx(c); self(o).on_event(ctx, event ? event : "", Entity(from)); });
    }
    static void end_play(void* o, Ps2Context* c) {
        guarded(c, [&] { Context ctx(c); self(o).end_play(ctx); });
    }

    static const Ps2Class* table(const char* name) {
        static_assert(std::is_base_of_v<Actor, T>, "an actor class derives from ps2::Actor");
        static_assert(std::is_default_constructible_v<T>, "an actor class needs a constructor without arguments");
        static const Ps2Class t = {
            name,
            c_fields().data(),
            static_cast<uint32_t>(c_fields().size()),
            ticks<T>::value,
            T::base,
            create, destroy, get_field, set_field,
            begin_play, tick, on_event, end_play,
        };
        return &t;
    }
};

}  // namespace detail

/// The engine's description of a class, under its name in the editor.
template <class T>
const Ps2Class* class_of(const char* name) {
    return detail::Class<T>::table(name);
}

}  // namespace ps2

/// One class for PS2_GAME_CLASSES, shown under its C++ name.
#define PS2_CLASS(T) ::ps2::class_of<T>(#T)

/// Hands the game's classes to the engine. Once per game, in one .cpp file.
#define PS2_GAME_CLASSES(...)                                                    \
    extern "C" const Ps2Class* const* ps2_game_classes(uint32_t* count) {        \
        static const Ps2Class* const list[] = {__VA_ARGS__};                     \
        *count = static_cast<uint32_t>(sizeof(list) / sizeof(list[0]));          \
        return list;                                                             \
    }
