//! Actor classes written in C++. Guide: `docs/manual/Cpp.md`.
//!
//! The engine stays Rust; a game's classes can be C++. They're described to the
//! engine by a table of plain C functions ([`Ps2Class`]), made for you by the
//! header `include/ps2/actor.hpp`, and they call the engine back through another
//! table ([`Ps2Api`]) that comes with every call. Nothing crosses the border but
//! numbers, flat structs and text, so the same works for a C++ DLL later.
//!
//! The C side of every struct here is in `include/ps2/engine.h`: change both
//! together, and raise [`PS2_API_VERSION`] when the API table changes.

use std::{
    ffi::{c_char, c_void, CStr, CString},
    sync::Arc,
};

use bevy::{ecs::entity_disabling::Disabled, prelude::*};
use ron::{value::Number, Value};

use super::{
    end_actor_with, run_actor, ActorClass, ActorContext, ActorRegistry, Begun, Call,
    Driver, PlaySet, StopSet,
};
use crate::{
    character::Character,
    render::draw_mode::{DrawMode, ShowFlag},
    widget::WidgetSpace,
    EngineMode,
};

/// Raised when [`Ps2Api`] changes; `engine.h` has the same number.
pub const PS2_API_VERSION: u32 = 6;

// --- What crosses the border (mirrored in engine.h) ---

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ps2Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ps2Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ps2Transform {
    pub translation: Ps2Vec3,
    pub rotation: Ps2Quat,
    pub scale: Ps2Vec3,
}

impl From<Vec3> for Ps2Vec3 {
    fn from(v: Vec3) -> Self {
        Self { x: v.x, y: v.y, z: v.z }
    }
}

impl From<Ps2Vec3> for Vec3 {
    fn from(v: Ps2Vec3) -> Self {
        Vec3::new(v.x, v.y, v.z)
    }
}

impl From<Transform> for Ps2Transform {
    fn from(t: Transform) -> Self {
        let q = t.rotation;
        Self {
            translation: t.translation.into(),
            rotation: Ps2Quat { x: q.x, y: q.y, z: q.z, w: q.w },
            scale: t.scale.into(),
        }
    }
}

impl From<Ps2Transform> for Transform {
    fn from(t: Ps2Transform) -> Self {
        let q = t.rotation;
        Transform {
            translation: t.translation.into(),
            rotation: Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize(),
            scale: t.scale.into(),
        }
    }
}

/// What a ray hit ([`super::Hit`] without its tags; ask `has_tag`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ps2Hit {
    /// The level object's root.
    pub object: u64,
    pub point: Ps2Vec3,
    pub normal: Ps2Vec3,
    pub distance: f32,
}

impl From<&super::Hit> for Ps2Hit {
    fn from(hit: &super::Hit) -> Self {
        Self {
            object: hit.object.to_bits(),
            point: hit.point.into(),
            normal: hit.normal.into(),
            distance: hit.distance,
        }
    }
}

/// A box lined up with the world's axes ([`super::Bounds`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ps2Bounds {
    pub center: Ps2Vec3,
    pub half_size: Ps2Vec3,
}

impl From<Ps2Quat> for Quat {
    fn from(q: Ps2Quat) -> Self {
        Quat::from_xyzw(q.x, q.y, q.z, q.w).normalize()
    }
}

/// `Ps2Field::kind`.
pub const PS2_FLOAT: u32 = 0;
pub const PS2_INT: u32 = 1;
pub const PS2_BOOL: u32 = 2;
pub const PS2_TEXT: u32 = 3;

/// A field of a class that the editor shows and levels save.
#[repr(C)]
pub struct Ps2Field {
    pub name: *const c_char,
    pub kind: u32,
}

/// A field's value: `number` for floats and ints, `boolean`, or `text`.
#[repr(C)]
pub struct Ps2Value {
    pub number: f64,
    pub boolean: bool,
    pub text: *const c_char,
}

/// Everything the engine needs to know about one C++ class.
#[repr(C)]
pub struct Ps2Class {
    pub name: *const c_char,
    pub fields: *const Ps2Field,
    pub field_count: u32,
    /// False if `tick` does nothing, to save the call.
    pub ticks: bool,
    /// What the class is built on: "Character", or null.
    pub base: *const c_char,
    pub create: extern "C" fn() -> *mut c_void,
    pub destroy: extern "C" fn(*mut c_void),
    pub get_field: extern "C" fn(*mut c_void, u32, *mut Ps2Value),
    pub set_field: extern "C" fn(*mut c_void, u32, *const Ps2Value),
    pub begin_play: extern "C" fn(*mut c_void, *mut Ps2Context),
    pub tick: extern "C" fn(*mut c_void, *mut Ps2Context),
    pub on_event: extern "C" fn(*mut c_void, *mut Ps2Context, *const c_char, u64),
    pub end_play: extern "C" fn(*mut c_void, *mut Ps2Context),
}

// SAFETY: class and field tables are constant data and functions, never
// changed after the game hands them over.
unsafe impl Sync for Ps2Field {}
unsafe impl Sync for Ps2Class {}

/// Passed to every callback: the engine's functions, and the actor they act for.
#[repr(C)]
pub struct Ps2Context {
    pub api: *const Ps2Api,
    pub inner: *mut c_void,
}

type Ctx = *mut c_void;
type Text = *const c_char;

/// The engine functions C++ can call: those of [`ActorContext`]. Entities are
/// `Entity::to_bits`, 0 for none.
#[repr(C)]
pub struct Ps2Api {
    pub version: u32,
    pub entity: extern "C" fn(Ctx) -> u64,
    pub dt: extern "C" fn(Ctx) -> f32,
    pub time: extern "C" fn(Ctx) -> f32,
    pub key_pressed: extern "C" fn(Ctx, Text) -> bool,
    pub key_just_pressed: extern "C" fn(Ctx, Text) -> bool,
    pub send: extern "C" fn(Ctx, u64, Text),
    pub after: extern "C" fn(Ctx, f32, Text),
    pub play_sound: extern "C" fn(Ctx, Text) -> u64,
    pub start_sound: extern "C" fn(Ctx, u64),
    pub stop_sound: extern "C" fn(Ctx, u64, f32),
    pub transform: extern "C" fn(Ctx) -> Ps2Transform,
    pub set_transform: extern "C" fn(Ctx, Ps2Transform),
    pub transform_of: extern "C" fn(Ctx, u64, *mut Ps2Transform) -> bool,
    pub set_transform_of: extern "C" fn(Ctx, u64, Ps2Transform) -> bool,
    pub distance_to: extern "C" fn(Ctx, u64) -> f32,
    pub find: extern "C" fn(Ctx, Text) -> u64,
    pub player: extern "C" fn(Ctx) -> u64,
    pub destroy: extern "C" fn(Ctx, u64),
    pub walk: extern "C" fn(Ctx, Ps2Vec3),
    pub walk_to: extern "C" fn(Ctx, Ps2Vec3, f32),
    pub can_see: extern "C" fn(Ctx, u64) -> bool,
    pub seen_by_player: extern "C" fn(Ctx) -> bool,
    pub walk_speed_of: extern "C" fn(Ctx, u64) -> f32,
    pub set_walk_speed_of: extern "C" fn(Ctx, u64, f32) -> bool,
    /// 0 info, 1 warning, 2 error.
    pub log: extern "C" fn(Ctx, u32, Text),
    /// `space`: 0 the player's view ([`WidgetSpace::Screen`]).
    pub show_widget: extern "C" fn(Ctx, Text, u32) -> u64,
    pub hide_widget: extern "C" fn(Ctx, u64),
    pub set_widget_text: extern "C" fn(Ctx, u64, Text, Text),
    pub has_tag: extern "C" fn(Ctx, u64, Text) -> bool,
    pub tag_count: extern "C" fn(Ctx, u64) -> u32,
    /// Copies tag `index` into `out` (`size` bytes with the NUL), cut if it
    /// doesn't fit; gives its whole length without the NUL, 0 if there's none.
    pub tag_of: extern "C" fn(Ctx, u64, u32, *mut c_char, u32) -> u32,
    /// Puts up to `max` of them in `out`; gives how many there are in all.
    pub find_all_tagged: extern "C" fn(Ctx, Text, *mut u64, u32) -> u32,
    pub add_tag: extern "C" fn(Ctx, u64, Text),
    pub remove_tag: extern "C" fn(Ctx, u64, Text),
    /// From, direction, max, `ignore_count` objects to leave out at `ignore`;
    /// fills `out` and gives true if it hit something.
    pub ray: extern "C" fn(Ctx, Ps2Vec3, Ps2Vec3, f32, *const u64, u32, *mut Ps2Hit) -> bool,
    pub look_ray: extern "C" fn(Ctx, f32, *mut Ps2Hit) -> bool,
    pub view_transform: extern "C" fn(Ctx) -> Ps2Transform,
    pub set_solid: extern "C" fn(Ctx, u64, bool),
    /// 0 without a player camera.
    pub view: extern "C" fn(Ctx) -> u64,
    /// Child, parent, offset.
    pub attach: extern "C" fn(Ctx, u64, u64, Ps2Transform),
    pub detach: extern "C" fn(Ctx, u64),
    /// Fills `out` and gives true if the object has meshes.
    pub bounds_of: extern "C" fn(Ctx, u64, *mut Ps2Bounds) -> bool,
    /// Center, half size, rotation, `ignore_count` objects at `ignore`; puts up
    /// to `max` in `out` and gives how many there are in all.
    pub overlap_box: extern "C" fn(Ctx, Ps2Vec3, Ps2Vec3, Ps2Quat, *const u64, u32, *mut u64, u32) -> u32,
    /// [`DrawMode::index`]; one it doesn't know is left alone.
    pub set_draw_mode: extern "C" fn(Ctx, u32),
    pub draw_mode: extern "C" fn(Ctx) -> u32,
    /// [`ShowFlag`] as a number: 0 fog, 1 sky, 2 particles.
    pub set_show_flag: extern "C" fn(Ctx, u32, bool),
    pub show_flag: extern "C" fn(Ctx, u32) -> bool,
}

// --- The API, on top of ActorContext ---

fn with<R>(ctx: Ctx, f: impl FnOnce(&mut ActorContext) -> R) -> R {
    // SAFETY: `inner` is always the `ActorContext` of the call in progress
    // (see `call_cpp`), alive and not otherwise borrowed while C++ runs.
    let ctx = unsafe { &mut *(ctx as *mut ActorContext<'static>) };
    f(ctx)
}

fn text<'a>(p: Text) -> &'a str {
    if p.is_null() {
        return "";
    }
    // SAFETY: C++ passes NUL-terminated text that lives through the call.
    unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("")
}

fn entity(bits: u64) -> Option<Entity> {
    (bits != 0).then(|| Entity::try_from_bits(bits).ok()).flatten()
}

fn bits(entity: Option<Entity>) -> u64 {
    entity.map_or(0, Entity::to_bits)
}

/// Keys by the name printed on them: "E", "1", "Space", "Shift", "F1"...
pub fn key_code(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [KeyCode; 10] =
        [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    const FS: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    let upper = name.to_ascii_uppercase();
    let mut chars = upper.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c {
            'A'..='Z' => Some(LETTERS[c as usize - 'A' as usize]),
            '0'..='9' => Some(DIGITS[c as usize - '0' as usize]),
            _ => None,
        };
    }
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
        return FS.get(n.wrapping_sub(1)).copied();
    }
    Some(match upper.as_str() {
        "SPACE" => Space,
        "ENTER" => Enter,
        "ESCAPE" => Escape,
        "TAB" => Tab,
        "BACKSPACE" => Backspace,
        "SHIFT" => ShiftLeft,
        "CTRL" => ControlLeft,
        "ALT" => AltLeft,
        "UP" => ArrowUp,
        "DOWN" => ArrowDown,
        "LEFT" => ArrowLeft,
        "RIGHT" => ArrowRight,
        _ => return None,
    })
}

extern "C" fn api_entity(ctx: Ctx) -> u64 {
    with(ctx, |ctx| ctx.entity().to_bits())
}
extern "C" fn api_dt(ctx: Ctx) -> f32 {
    with(ctx, |ctx| ctx.dt())
}
extern "C" fn api_time(ctx: Ctx) -> f32 {
    with(ctx, |ctx| ctx.time())
}
extern "C" fn api_key_pressed(ctx: Ctx, key: Text) -> bool {
    with(ctx, |ctx| key_code(text(key)).is_some_and(|k| ctx.key_pressed(k)))
}
extern "C" fn api_key_just_pressed(ctx: Ctx, key: Text) -> bool {
    with(ctx, |ctx| key_code(text(key)).is_some_and(|k| ctx.key_just_pressed(k)))
}
extern "C" fn api_send(ctx: Ctx, to: u64, event: Text) {
    with(ctx, |ctx| {
        if let Some(to) = entity(to) {
            ctx.send(to, text(event));
        }
    })
}
extern "C" fn api_after(ctx: Ctx, seconds: f32, event: Text) {
    with(ctx, |ctx| ctx.after(seconds, text(event)))
}
extern "C" fn api_play_sound(ctx: Ctx, sound: Text) -> u64 {
    with(ctx, |ctx| bits(ctx.play_sound(text(sound))))
}
extern "C" fn api_start_sound(ctx: Ctx, object: u64) {
    with(ctx, |ctx| entity(object).map(|o| ctx.start_sound(o)));
}
extern "C" fn api_stop_sound(ctx: Ctx, what: u64, seconds: f32) {
    with(ctx, |ctx| entity(what).map(|w| ctx.stop_sound(w, seconds)));
}
extern "C" fn api_transform(ctx: Ctx) -> Ps2Transform {
    with(ctx, |ctx| ctx.transform().into())
}
extern "C" fn api_set_transform(ctx: Ctx, transform: Ps2Transform) {
    with(ctx, |ctx| ctx.set_transform(transform.into()))
}
extern "C" fn api_transform_of(ctx: Ctx, of: u64, out: *mut Ps2Transform) -> bool {
    let found = with(ctx, |ctx| entity(of).and_then(|e| ctx.get::<Transform>(e).copied()));
    match (found, out.is_null()) {
        (Some(transform), false) => {
            // SAFETY: C++ passes a pointer to its own Ps2Transform.
            unsafe { *out = transform.into() };
            true
        }
        _ => false,
    }
}
extern "C" fn api_set_transform_of(ctx: Ctx, of: u64, transform: Ps2Transform) -> bool {
    with(ctx, |ctx| {
        let Some(mut t) = entity(of).and_then(|e| ctx.get_mut::<Transform>(e)) else {
            return false;
        };
        *t = transform.into();
        true
    })
}
extern "C" fn api_distance_to(ctx: Ctx, to: u64) -> f32 {
    with(ctx, |ctx| entity(to).map_or(f32::INFINITY, |e| ctx.distance_to(e)))
}
extern "C" fn api_find(ctx: Ctx, name: Text) -> u64 {
    with(ctx, |ctx| bits(ctx.find(text(name))))
}
extern "C" fn api_player(ctx: Ctx) -> u64 {
    with(ctx, |ctx| bits(ctx.player()))
}
extern "C" fn api_destroy(ctx: Ctx, what: u64) {
    with(ctx, |ctx| entity(what).map(|e| ctx.destroy(e)));
}
extern "C" fn api_walk(ctx: Ctx, direction: Ps2Vec3) {
    with(ctx, |ctx| ctx.walk(direction.into()))
}
extern "C" fn api_walk_to(ctx: Ctx, point: Ps2Vec3, stop_at: f32) {
    with(ctx, |ctx| ctx.walk_to(point.into(), stop_at))
}
extern "C" fn api_can_see(ctx: Ctx, target: u64) -> bool {
    with(ctx, |ctx| entity(target).is_some_and(|t| ctx.can_see(t)))
}
extern "C" fn api_seen_by_player(ctx: Ctx) -> bool {
    with(ctx, |ctx| ctx.seen_by_player())
}
extern "C" fn api_walk_speed_of(ctx: Ctx, of: u64) -> f32 {
    with(ctx, |ctx| entity(of).and_then(|e| ctx.get::<Character>(e)).map_or(0.0, |c| c.walk_speed))
}
extern "C" fn api_set_walk_speed_of(ctx: Ctx, of: u64, speed: f32) -> bool {
    with(ctx, |ctx| {
        let Some(mut character) = entity(of).and_then(|e| ctx.get_mut::<Character>(e)) else {
            return false;
        };
        character.walk_speed = speed;
        true
    })
}
extern "C" fn api_log(ctx: Ctx, level: u32, message: Text) {
    let who = with(ctx, |ctx| {
        let e = ctx.entity();
        ctx.get::<Name>(e).map_or_else(|| e.to_string(), |n| n.to_string())
    });
    match level {
        0 => info!("{who}: {}", text(message)),
        1 => warn!("{who}: {}", text(message)),
        _ => error!("{who}: {}", text(message)),
    }
}

extern "C" fn api_show_widget(ctx: Ctx, widget: Text, space: u32) -> u64 {
    if space != 0 {
        warn!("show_widget: no widget space {space}; 0 is the player's view");
        return 0;
    }
    with(ctx, |ctx| ctx.show_widget(text(widget), WidgetSpace::Screen).to_bits())
}
extern "C" fn api_hide_widget(ctx: Ctx, widget: u64) {
    with(ctx, |ctx| entity(widget).map(|w| ctx.hide_widget(w)));
}
extern "C" fn api_set_widget_text(ctx: Ctx, widget: u64, part: Text, value: Text) {
    with(ctx, |ctx| entity(widget).map(|w| ctx.set_text(w, text(part), text(value))));
}

extern "C" fn api_has_tag(ctx: Ctx, of: u64, tag: Text) -> bool {
    with(ctx, |ctx| entity(of).is_some_and(|e| ctx.has_tag(e, text(tag))))
}
extern "C" fn api_tag_count(ctx: Ctx, of: u64) -> u32 {
    with(ctx, |ctx| entity(of).map_or(0, |e| ctx.tags_of(e).len() as u32))
}
extern "C" fn api_tag_of(ctx: Ctx, of: u64, index: u32, out: *mut c_char, size: u32) -> u32 {
    let tag = with(ctx, |ctx| entity(of).and_then(|e| ctx.tags_of(e).into_iter().nth(index as usize)));
    let Some(tag) = tag else { return 0 };
    if !out.is_null() && size > 0 {
        let n = tag.len().min(size as usize - 1);
        // SAFETY: C++ gives `size` writable bytes at `out`.
        unsafe {
            std::ptr::copy_nonoverlapping(tag.as_ptr().cast::<c_char>(), out, n);
            *out.add(n) = 0;
        }
    }
    tag.len() as u32
}
extern "C" fn api_find_all_tagged(ctx: Ctx, tag: Text, out: *mut u64, max: u32) -> u32 {
    let found = with(ctx, |ctx| ctx.find_all_tagged(text(tag)));
    if !out.is_null() {
        for (i, e) in found.iter().take(max as usize).enumerate() {
            // SAFETY: C++ gives room for `max` entities at `out`.
            unsafe { *out.add(i) = e.to_bits() };
        }
    }
    found.len() as u32
}

extern "C" fn api_add_tag(ctx: Ctx, of: u64, tag: Text) {
    with(ctx, |ctx| entity(of).map(|e| ctx.add_tag(e, text(tag))));
}
extern "C" fn api_remove_tag(ctx: Ctx, of: u64, tag: Text) {
    with(ctx, |ctx| entity(of).map(|e| ctx.remove_tag(e, text(tag))));
}

fn put_hit(hit: Option<super::Hit>, out: *mut Ps2Hit) -> bool {
    let Some(hit) = hit else { return false };
    if !out.is_null() {
        // SAFETY: C++ passes a pointer to its own Ps2Hit.
        unsafe { *out = (&hit).into() };
    }
    true
}
extern "C" fn api_ray(
    ctx: Ctx,
    from: Ps2Vec3,
    direction: Ps2Vec3,
    max: f32,
    ignore: *const u64,
    ignore_count: u32,
    out: *mut Ps2Hit,
) -> bool {
    let ignore = entities(ignore, ignore_count);
    let hit = with(ctx, |ctx| ctx.ray_ignoring(from.into(), direction.into(), max, &ignore));
    put_hit(hit, out)
}
extern "C" fn api_look_ray(ctx: Ctx, max: f32, out: *mut Ps2Hit) -> bool {
    put_hit(with(ctx, |ctx| ctx.look_ray(max)), out)
}
extern "C" fn api_view_transform(ctx: Ctx) -> Ps2Transform {
    with(ctx, |ctx| ctx.view_transform().into())
}
extern "C" fn api_set_solid(ctx: Ctx, of: u64, solid: bool) {
    with(ctx, |ctx| entity(of).map(|e| ctx.set_solid(e, solid)));
}

/// `count` entities from C++ at `at`, those that are real.
fn entities(at: *const u64, count: u32) -> Vec<Entity> {
    if at.is_null() || count == 0 {
        return Vec::new();
    }
    // SAFETY: C++ gives `count` entities at `at`.
    let bits = unsafe { std::slice::from_raw_parts(at, count as usize) };
    bits.iter().filter_map(|b| entity(*b)).collect()
}
extern "C" fn api_view(ctx: Ctx) -> u64 {
    with(ctx, |ctx| ctx.view().map_or(0, Entity::to_bits))
}
extern "C" fn api_attach(ctx: Ctx, child: u64, parent: u64, offset: Ps2Transform) {
    with(ctx, |ctx| {
        if let (Some(child), Some(parent)) = (entity(child), entity(parent)) {
            ctx.attach(child, parent, offset.into());
        }
    });
}
extern "C" fn api_detach(ctx: Ctx, child: u64) {
    with(ctx, |ctx| entity(child).map(|e| ctx.detach(e)));
}
extern "C" fn api_bounds_of(ctx: Ctx, of: u64, out: *mut Ps2Bounds) -> bool {
    let Some(bounds) = with(ctx, |ctx| entity(of).and_then(|e| ctx.bounds_of(e))) else { return false };
    if !out.is_null() {
        // SAFETY: C++ passes a pointer to its own Ps2Bounds.
        unsafe { *out = Ps2Bounds { center: bounds.center.into(), half_size: bounds.half_size.into() } };
    }
    true
}
#[allow(clippy::too_many_arguments)]
extern "C" fn api_overlap_box(
    ctx: Ctx,
    center: Ps2Vec3,
    half_size: Ps2Vec3,
    rotation: Ps2Quat,
    ignore: *const u64,
    ignore_count: u32,
    out: *mut u64,
    max: u32,
) -> u32 {
    let ignore = entities(ignore, ignore_count);
    let found = with(ctx, |ctx| ctx.overlap_box(center.into(), half_size.into(), rotation.into(), &ignore));
    if !out.is_null() {
        for (i, e) in found.iter().take(max as usize).enumerate() {
            // SAFETY: C++ gives room for `max` entities at `out`.
            unsafe { *out.add(i) = e.to_bits() };
        }
    }
    found.len() as u32
}

extern "C" fn api_set_draw_mode(ctx: Ctx, mode: u32) {
    if let Some(mode) = DrawMode::from_index(mode) {
        with(ctx, |ctx| ctx.set_draw_mode(mode));
    }
}

extern "C" fn api_draw_mode(ctx: Ctx) -> u32 {
    with(ctx, |ctx| ctx.draw_mode().index())
}

extern "C" fn api_set_show_flag(ctx: Ctx, flag: u32, on: bool) {
    if let Some(flag) = ShowFlag::from_index(flag) {
        with(ctx, |ctx| ctx.set_show_flag(flag, on));
    }
}

extern "C" fn api_show_flag(ctx: Ctx, flag: u32) -> bool {
    ShowFlag::from_index(flag).is_some_and(|flag| with(ctx, |ctx| ctx.show_flag(flag)))
}

static API: Ps2Api = Ps2Api {
    version: PS2_API_VERSION,
    entity: api_entity,
    dt: api_dt,
    time: api_time,
    key_pressed: api_key_pressed,
    key_just_pressed: api_key_just_pressed,
    send: api_send,
    after: api_after,
    play_sound: api_play_sound,
    start_sound: api_start_sound,
    stop_sound: api_stop_sound,
    transform: api_transform,
    set_transform: api_set_transform,
    transform_of: api_transform_of,
    set_transform_of: api_set_transform_of,
    distance_to: api_distance_to,
    find: api_find,
    player: api_player,
    destroy: api_destroy,
    walk: api_walk,
    walk_to: api_walk_to,
    can_see: api_can_see,
    seen_by_player: api_seen_by_player,
    walk_speed_of: api_walk_speed_of,
    set_walk_speed_of: api_set_walk_speed_of,
    log: api_log,
    show_widget: api_show_widget,
    hide_widget: api_hide_widget,
    set_widget_text: api_set_widget_text,
    has_tag: api_has_tag,
    tag_count: api_tag_count,
    tag_of: api_tag_of,
    find_all_tagged: api_find_all_tagged,
    add_tag: api_add_tag,
    remove_tag: api_remove_tag,
    ray: api_ray,
    look_ray: api_look_ray,
    view_transform: api_view_transform,
    set_solid: api_set_solid,
    view: api_view,
    attach: api_attach,
    detach: api_detach,
    bounds_of: api_bounds_of,
    overlap_box: api_overlap_box,
    set_draw_mode: api_set_draw_mode,
    draw_mode: api_draw_mode,
    set_show_flag: api_set_show_flag,
    show_flag: api_show_flag,
};

// --- C++ objects in the world ---

/// A class table from C++; it lives as long as the program.
#[derive(Clone, Copy)]
struct ClassRef(&'static Ps2Class);

// SAFETY: a class table is constant data and functions.
unsafe impl Send for ClassRef {}
unsafe impl Sync for ClassRef {}

/// One C++ object, deleted with its last handle.
struct Object {
    class: ClassRef,
    ptr: *mut c_void,
}

// SAFETY: actors only run in exclusive systems, one call at a time.
unsafe impl Send for Object {}
unsafe impl Sync for Object {}

impl Drop for Object {
    fn drop(&mut self) {
        (self.class.0.destroy)(self.ptr);
    }
}

/// The C++ object of an actor whose class is C++.
#[derive(Component, Clone)]
pub struct CppActor(Arc<Object>);

impl CppActor {
    /// The class's name.
    pub fn class(&self) -> &str {
        text(self.0.class.0.name)
    }
}

fn call_cpp(world: &mut World, e: Entity, call: Call) {
    if world.get_entity(e).map_or(true, |e| e.contains::<Disabled>()) {
        return;
    }
    // A handle of its own, so the object stays alive even if the call
    // removes it from the entity.
    let Some(object) = world.get::<CppActor>(e).map(|a| a.0.clone()) else {
        return;
    };
    let class = object.class.0;
    let mut actor_ctx = ActorContext { world, entity: e };
    let mut ctx = Ps2Context {
        api: &API,
        inner: &mut actor_ctx as *mut ActorContext as *mut c_void,
    };
    let (ptr, ctx) = (object.ptr, &mut ctx as *mut Ps2Context);
    match call {
        Call::Begin => (class.begin_play)(ptr, ctx),
        Call::Event(name, from) => {
            let name = CString::new(name).unwrap_or_default();
            (class.on_event)(ptr, ctx, name.as_ptr(), from.to_bits());
        }
        Call::Tick => (class.tick)(ptr, ctx),
        Call::End => (class.end_play)(ptr, ctx),
    }
}

const DRIVER: Driver = Driver {
    call: call_cpp,
    ticks: |world, e| world.get::<CppActor>(e).is_some_and(|a| a.0.class.0.ticks),
    remove: |entity| {
        entity.remove::<CppActor>();
    },
};

fn run_cpp_actors(world: &mut World, actors: &mut QueryState<(Entity, Has<Begun>), With<CppActor>>) {
    let actors: Vec<_> = actors.iter(world).collect();
    for (e, has_begun) in actors {
        run_actor(world, e, has_begun, &DRIVER);
    }
}

fn end_cpp_actor(world: &mut World, e: Entity) {
    end_actor_with(world, e, &DRIVER);
}

fn end_all_cpp_actors(world: &mut World, actors: &mut QueryState<Entity, With<CppActor>>) {
    let actors: Vec<Entity> = actors.iter(world).collect();
    for e in actors {
        end_cpp_actor(world, e);
    }
}

// --- Fields ---

fn fields(class: &Ps2Class) -> &[Ps2Field] {
    if class.fields.is_null() || class.field_count == 0 {
        return &[];
    }
    // SAFETY: the table says how many fields it points to.
    unsafe { std::slice::from_raw_parts(class.fields, class.field_count as usize) }
}

fn get_field(class: &Ps2Class, object: *mut c_void, index: usize) -> Value {
    let mut value = Ps2Value { number: 0.0, boolean: false, text: std::ptr::null() };
    (class.get_field)(object, index as u32, &mut value);
    match fields(class)[index].kind {
        // As Rust saves an f32: 0.1, not 0.10000000149.
        PS2_FLOAT => Value::Number(Number::new(
            format!("{:?}", value.number as f32).parse::<f64>().unwrap_or(0.0),
        )),
        PS2_INT => Value::Number(Number::Integer(value.number as i64)),
        PS2_BOOL => Value::Bool(value.boolean),
        _ => Value::String(text(value.text).to_owned()),
    }
}

fn set_field(class: &Ps2Class, object: *mut c_void, index: usize, value: &Value) -> Result<(), String> {
    let field = &fields(class)[index];
    let name = text(field.name);
    let wrong = || format!("{name}: {value:?} is the wrong kind of value");
    let mut out = Ps2Value { number: 0.0, boolean: false, text: std::ptr::null() };
    let held;
    match (field.kind, value) {
        (PS2_FLOAT | PS2_INT, Value::Number(n)) => out.number = n.into_f64(),
        (PS2_BOOL, Value::Bool(b)) => out.boolean = *b,
        (PS2_TEXT, Value::String(s)) => {
            held = CString::new(s.as_str()).map_err(|_| wrong())?;
            out.text = held.as_ptr();
        }
        _ => return Err(wrong()),
    }
    (class.set_field)(object, index as u32, &out);
    Ok(())
}

// --- Registering ---

/// What a C++ game hands the engine: its classes. Made by `PS2_GAME_CLASSES`
/// in `actor.hpp`.
pub type CppGameEntry = unsafe extern "C" fn(count: *mut u32) -> *const *const Ps2Class;

pub trait CppAppExt {
    /// Makes every class of a C++ game available to levels and the editor,
    /// like [`super::ActorAppExt::add_actor`] does for one Rust class.
    fn add_cpp_game(&mut self, entry: CppGameEntry) -> &mut Self;
}

impl CppAppExt for App {
    fn add_cpp_game(&mut self, entry: CppGameEntry) -> &mut Self {
        let mut count = 0u32;
        // SAFETY: `entry` is the game's PS2_GAME_CLASSES function, which gives
        // `count` pointers to class tables that live as long as the program.
        let list = unsafe { entry(&mut count) };
        let classes: Vec<&'static Ps2Class> = if list.is_null() {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(list, count as usize) }
                .iter()
                .filter_map(|class| unsafe { class.as_ref() })
                .collect()
        };
        self.init_resource::<ActorRegistry>();
        for class in classes {
            add_class(self, class);
        }
        // One set of systems runs every C++ class, however many games add theirs.
        if self.world().contains_resource::<CppSystems>() {
            return self;
        }
        self.init_resource::<CppSystems>()
            .add_systems(Update, run_cpp_actors.in_set(PlaySet::Actors))
            .add_systems(OnExit(EngineMode::Playing), end_all_cpp_actors.in_set(StopSet::EndPlay))
    }
}

#[derive(Resource, Default)]
struct CppSystems;

fn add_class(app: &mut App, class: &'static Ps2Class) {
    let name = text(class.name).to_owned();
    let class = ClassRef(class);

    let sample = Object { class, ptr: (class.0.create)() };
    let mut defaults: Vec<(String, Value)> = fields(class.0)
        .iter()
        .enumerate()
        .map(|(i, field)| (text(field.name).to_owned(), get_field(class.0, sample.ptr, i)))
        .collect();
    defaults.sort_by(|a, b| a.0.cmp(&b.0));
    drop(sample);

    let insert = Arc::new(move |entity: &mut EntityWorldMut, data: &super::ActorData| {
        match text(class.0.base) {
            "" => {}
            // Like `#[require(Character)]` on a Rust class.
            "Character" => {
                if !entity.contains::<Character>() {
                    entity.insert(Character::default());
                }
            }
            other => return Err(format!("can't be built on \"{other}\"; only on Character")),
        }
        let object = Object { class, ptr: (class.0.create)() };
        for (i, field) in fields(class.0).iter().enumerate() {
            // Fields the level doesn't mention keep their default; fields the
            // class no longer has are ignored, as for Rust classes.
            if let Some(value) = data.fields.get(text(field.name)) {
                set_field(class.0, object.ptr, i, value)?;
            }
        }
        entity.insert(CppActor(Arc::new(object)));
        Ok(())
    });
    let actor = ActorClass { defaults, insert, end: end_cpp_actor };
    app.world_mut().resource_mut::<ActorRegistry>().0.insert(name, actor);
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::{
        actor::{send_event, ActorData},
        level::{spawn_object, LevelObjectData, ObjectKind},
        player::PlayerCamera,
        testing::{run, stop, test_app},
    };

    /// What the fake class's callbacks were called with.
    static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn log(line: String) {
        LOG.lock().unwrap().push(line);
    }

    /// A class made the way `actor.hpp` makes one, but in Rust, so the engine
    /// is checked without a C++ compiler.
    struct Fake {
        speed: f32,
        count: i32,
        on: bool,
        label: CString,
    }

    const NAMES: [&CStr; 4] = [c"speed", c"count", c"on", c"label"];
    static FIELDS: [Ps2Field; 4] = [
        Ps2Field { name: NAMES[0].as_ptr(), kind: PS2_FLOAT },
        Ps2Field { name: NAMES[1].as_ptr(), kind: PS2_INT },
        Ps2Field { name: NAMES[2].as_ptr(), kind: PS2_BOOL },
        Ps2Field { name: NAMES[3].as_ptr(), kind: PS2_TEXT },
    ];

    fn fake<'a>(o: *mut c_void) -> &'a mut Fake {
        unsafe { &mut *(o as *mut Fake) }
    }
    fn api<'a>(c: *mut Ps2Context) -> (&'a Ps2Api, Ctx) {
        let c = unsafe { &*c };
        (unsafe { &*c.api }, c.inner)
    }

    extern "C" fn create() -> *mut c_void {
        let fake = Fake { speed: 0.5, count: 3, on: false, label: c"x".into() };
        Box::into_raw(Box::new(fake)) as *mut c_void
    }
    extern "C" fn destroy(o: *mut c_void) {
        drop(unsafe { Box::from_raw(o as *mut Fake) });
    }
    extern "C" fn get_field(o: *mut c_void, i: u32, out: *mut Ps2Value) {
        let (f, out) = (fake(o), unsafe { &mut *out });
        match i {
            0 => out.number = f.speed as f64,
            1 => out.number = f.count as f64,
            2 => out.boolean = f.on,
            _ => out.text = f.label.as_ptr(),
        }
    }
    extern "C" fn set_field(o: *mut c_void, i: u32, v: *const Ps2Value) {
        let (f, v) = (fake(o), unsafe { &*v });
        match i {
            0 => f.speed = v.number as f32,
            1 => f.count = v.number as i32,
            2 => f.on = v.boolean,
            _ => f.label = CString::from(unsafe { CStr::from_ptr(v.text) }),
        }
    }
    extern "C" fn begin_play(o: *mut c_void, c: *mut Ps2Context) {
        let (api, ctx) = api(c);
        let f = fake(o);
        let label = f.label.to_str().unwrap();
        log(format!("begin {label} {} {} {}", f.speed, f.count, f.on));
        (api.after)(ctx, 0.2, c"ring".as_ptr());
    }
    extern "C" fn tick(o: *mut c_void, c: *mut Ps2Context) {
        let (api, ctx) = api(c);
        let mut t = (api.transform)(ctx);
        t.translation.x += fake(o).speed * (api.dt)(ctx);
        (api.set_transform)(ctx, t);
    }
    extern "C" fn on_event(_: *mut c_void, _: *mut Ps2Context, event: *const c_char, _: u64) {
        log(format!("event {}", text(event)));
    }
    extern "C" fn end_play(_: *mut c_void, _: *mut Ps2Context) {
        log("end".into());
    }

    static CLASS: Ps2Class = Ps2Class {
        name: c"Fake".as_ptr(),
        fields: FIELDS.as_ptr(),
        field_count: 4,
        ticks: true,
        base: c"Character".as_ptr(),
        create,
        destroy,
        get_field,
        set_field,
        begin_play,
        tick,
        on_event,
        end_play,
    };

    struct List([*const Ps2Class; 1]);
    unsafe impl Sync for List {}
    static LIST: List = List([&CLASS]);

    unsafe extern "C" fn game(count: *mut u32) -> *const *const Ps2Class {
        unsafe { *count = 1 };
        LIST.0.as_ptr()
    }

    #[test]
    fn cpp_classes_work_like_rust_ones() {
        let mut app = test_app(60.0);
        app.add_cpp_game(game).add_cpp_game(game); // twice changes nothing

        // The editor sees the fields, sorted, with the class's defaults.
        let registry = app.world().resource::<ActorRegistry>();
        let defaults = &registry.0["Fake"].defaults;
        let names: Vec<_> = defaults.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["count", "label", "on", "speed"]);
        assert_eq!(defaults[3].1, Value::Number(Number::new(0.5)));
        assert_eq!(defaults[0].1, Value::Number(Number::Integer(3)));

        let mut actor = ActorData::new("Fake");
        actor.set("speed", "2").unwrap(); // a whole number for a decimal field
        actor.set("label", "\"a\"").unwrap();
        let data = LevelObjectData::new("a", Transform::IDENTITY, ObjectKind::Empty).with_actor(actor);
        let a = spawn_object(app.world_mut(), &data);
        run(&mut app, 0.1);
        assert!(app.world().get::<Character>(a).is_some(), "built on Character");
        send_event(app.world_mut(), a, "poke");
        run(&mut app, 0.9);
        let x = app.world().get::<Transform>(a).unwrap().translation.x;
        assert!((x - 2.0).abs() < 0.1, "ticked at its speed: {x}");

        stop(&mut app);
        assert!(app.world().get::<CppActor>(a).is_none());
        assert!(app.world().get::<Character>(a).is_none(), "Stop takes off what came with it");
        let log = LOG.lock().unwrap().clone();
        assert_eq!(log, ["begin a 2 3 false", "event poke", "event ring", "end"]);

        // A value of the wrong kind is refused, as for Rust classes.
        let mut wrong = ActorData::new("Fake");
        wrong.set("on", "\"yes\"").unwrap();
        let insert = app.world().resource::<ActorRegistry>().0["Fake"].insert.clone();
        let e = app.world_mut().spawn_empty().id();
        assert!(insert(&mut app.world_mut().entity_mut(e), &wrong).is_err());
    }

    #[test]
    fn tags_from_cpp() {
        let mut app = test_app(60.0);
        let data = LevelObjectData {
            tags: vec!["Item.Key.Red".into(), "Pickup".into()],
            ..LevelObjectData::new("key", Transform::IDENTITY, ObjectKind::Empty)
        };
        let key = spawn_object(app.world_mut(), &data).to_bits();
        spawn_object(app.world_mut(), &LevelObjectData { name: "other".into(), ..data });
        let mut actx = ActorContext { world: app.world_mut(), entity: Entity::from_bits(key) };
        let ctx = &mut actx as *mut ActorContext as Ctx;
        let t = |s: &str| CString::new(s).unwrap();

        assert!((API.has_tag)(ctx, key, t("Item.Key").as_ptr()));
        assert!(!(API.has_tag)(ctx, key, t("Door").as_ptr()));
        assert!(!(API.has_tag)(ctx, 0, t("Pickup").as_ptr()));
        assert_eq!((API.tag_count)(ctx, key), 2);
        assert_eq!((API.tag_count)(ctx, 0), 0);

        // Cut to fit, with the whole length given back.
        let mut buf = [1 as c_char; 5];
        assert_eq!((API.tag_of)(ctx, key, 0, buf.as_mut_ptr(), 5), 12);
        assert_eq!(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_str(), Ok("Item"));
        assert_eq!((API.tag_of)(ctx, key, 1, buf.as_mut_ptr(), 5), 6);
        assert_eq!((API.tag_of)(ctx, key, 2, buf.as_mut_ptr(), 5), 0);
        assert_eq!((API.tag_of)(ctx, key, 0, std::ptr::null_mut(), 0), 12);

        let mut out = [0u64; 1];
        assert_eq!((API.find_all_tagged)(ctx, t("Pickup").as_ptr(), std::ptr::null_mut(), 0), 2);
        assert_eq!((API.find_all_tagged)(ctx, t("Pickup").as_ptr(), out.as_mut_ptr(), 1), 2);
        assert_eq!(out, [key], "only as many as there's room for, in order");
        assert_eq!((API.find_all_tagged)(ctx, t("Candle").as_ptr(), out.as_mut_ptr(), 1), 0);
    }

    #[test]
    fn rays_view_and_solid_from_cpp() {
        let mut app = test_app(60.0);
        app.world_mut().spawn((Transform::default(), PlayerCamera));
        let player = LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player);
        spawn_object(app.world_mut(), &crate::testing::floor());
        spawn_object(app.world_mut(), &player);
        let mut box_data = crate::testing::solid(
            crate::level::Shape::Cuboid { size: [1.0; 3] },
            Transform::from_xyz(0.0, 1.5, -2.0),
        );
        box_data.tags = vec!["Pickup".into()];
        let thing = spawn_object(app.world_mut(), &box_data);
        let behind = spawn_object(app.world_mut(), &LevelObjectData {
            transform: (&Transform::from_xyz(0.0, 1.5, -5.0)).into(),
            ..box_data
        });
        run(&mut app, 0.3);
        let mut actx = ActorContext { world: app.world_mut(), entity: thing };
        let ctx = &mut actx as *mut ActorContext as Ctx;

        let mut hit = Ps2Hit::default();
        assert!((API.look_ray)(ctx, 3.0, &mut hit));
        assert_eq!(hit.object, thing.to_bits());
        assert!((hit.normal.z - 1.0).abs() < 0.01 && hit.distance > 1.0);
        assert!(!(API.look_ray)(ctx, 1.0, &mut hit));
        assert!((API.look_ray)(ctx, 3.0, std::ptr::null_mut()), "no room for the hit is fine");

        // Between the player and the first box: the box is this actor, so it's left out.
        let (from, back) = (Ps2Vec3 { x: 0.0, y: 1.5, z: -1.0 }, Ps2Vec3 { x: 0.0, y: 0.0, z: -1.0 });
        assert!((API.ray)(ctx, from, back, 10.0, std::ptr::null(), 0, &mut hit));
        assert_eq!(hit.object, behind.to_bits(), "not itself");
        let ignore = [behind.to_bits()];
        assert!(!(API.ray)(ctx, from, back, 10.0, ignore.as_ptr(), 1, &mut hit));

        let view: Transform = (API.view_transform)(ctx).into();
        assert!(view.forward().abs_diff_eq(Vec3::NEG_Z, 0.01));

        (API.add_tag)(ctx, thing.to_bits(), c"Held".as_ptr());
        assert_eq!((API.tag_count)(ctx, thing.to_bits()), 2);
        (API.remove_tag)(ctx, thing.to_bits(), c"Pickup".as_ptr());
        assert!(!(API.has_tag)(ctx, thing.to_bits(), c"Pickup".as_ptr()));
        (API.set_solid)(ctx, thing.to_bits(), false);
        run(&mut app, 0.1);
        let mut actx = ActorContext { world: app.world_mut(), entity: behind };
        let ctx = &mut actx as *mut ActorContext as Ctx;
        assert!((API.look_ray)(ctx, 10.0, &mut hit) && hit.object == behind.to_bits(), "through it");
    }

    #[test]
    fn attach_bounds_and_overlaps_from_cpp() {
        let mut app = test_app(60.0);
        let view = app.world_mut().spawn((Transform::from_xyz(0.0, 1.5, 0.0), PlayerCamera)).id();
        let shape = crate::level::Shape::Cuboid { size: [1.0; 3] };
        let thing = spawn_object(app.world_mut(), &crate::testing::solid(shape.clone(), Transform::from_xyz(0.0, 0.5, -3.0)));
        let me = spawn_object(app.world_mut(), &crate::testing::solid(shape, Transform::from_xyz(5.0, 0.5, 0.0)));
        run(&mut app, 0.2);
        let mut actx = ActorContext { world: app.world_mut(), entity: me };
        let ctx = &mut actx as *mut ActorContext as Ctx;

        let mut bounds = Ps2Bounds::default();
        assert!((API.bounds_of)(ctx, thing.to_bits(), &mut bounds));
        assert_eq!((Vec3::from(bounds.center), Vec3::from(bounds.half_size)), (Vec3::new(0.0, 0.5, -3.0), Vec3::splat(0.5)));
        assert!(!(API.bounds_of)(ctx, 0, &mut bounds));

        // Across its surface: a box wholly inside a mesh touches none of it.
        let (centre, half) = (Ps2Vec3 { x: 0.0, y: 1.0, z: -3.0 }, Ps2Vec3 { x: 0.2, y: 0.2, z: 0.2 });
        let turn = Ps2Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
        let mut out = [0u64; 2];
        assert_eq!((API.overlap_box)(ctx, centre, half, turn, std::ptr::null(), 0, out.as_mut_ptr(), 2), 1);
        assert_eq!(out[0], thing.to_bits());
        let ignore = [thing.to_bits()];
        assert_eq!((API.overlap_box)(ctx, centre, half, turn, ignore.as_ptr(), 1, std::ptr::null_mut(), 0), 0);

        assert_eq!((API.view)(ctx), view.to_bits());
        let ahead: Ps2Transform = Transform::from_xyz(0.0, 0.0, -1.0).into();
        (API.attach)(ctx, thing.to_bits(), view.to_bits(), ahead);
        assert_eq!(actx.get::<ChildOf>(thing).map(ChildOf::parent), Some(view));
        let ctx = &mut actx as *mut ActorContext as Ctx;
        (API.detach)(ctx, thing.to_bits());
        assert!(actx.get::<ChildOf>(thing).is_none());
        assert_eq!(actx.get::<Transform>(thing).unwrap().translation, Vec3::new(0.0, 1.5, -1.0));
    }

    #[test]
    fn draw_mode_and_show_flags_from_cpp() {
        let mut app = test_app(60.0);
        let me = app.world_mut().spawn(Transform::default()).id();
        let mut actx = ActorContext { world: app.world_mut(), entity: me };
        let ctx = &mut actx as *mut ActorContext as Ctx;
        assert_eq!((API.draw_mode)(ctx), DrawMode::Lit.index());
        (API.set_draw_mode)(ctx, DrawMode::LightingOnly.index());
        (API.set_draw_mode)(ctx, 99); // not one: left alone
        assert_eq!((API.draw_mode)(ctx), 4);
        assert!((API.show_flag)(ctx, 0));
        (API.set_show_flag)(ctx, 0, false);
        (API.set_show_flag)(ctx, 7, false);
        assert!(!(API.show_flag)(ctx, 0) && (API.show_flag)(ctx, 1) && !(API.show_flag)(ctx, 7));
        assert_eq!(*app.world().resource::<DrawMode>(), DrawMode::LightingOnly);
        assert!(!app.world().resource::<crate::render::draw_mode::ShowFlags>().fog);
    }

    #[test]
    fn keys_by_their_names() {
        assert_eq!(key_code("e"), Some(KeyCode::KeyE));
        assert_eq!(key_code("7"), Some(KeyCode::Digit7));
        assert_eq!(key_code("F12"), Some(KeyCode::F12));
        assert_eq!(key_code("Space"), Some(KeyCode::Space));
        assert_eq!(key_code("F13"), None);
        assert_eq!(key_code("nothing"), None);
    }
}
