//! The level's **wind** and what sways in it: grass, plants and trees from
//! Blender, a sign, a rope. Unreal: a Wind Directional Source, and foliage whose
//! material uses Simple Grass Wind.
//!
//! * The wind of a level is its direction and strength ([`Wind`], Level Settings;
//!   game code: `sky.set_wind_strength`). One place for all that should agree on
//!   it: [`WindMotion`] has where its gusts are now.
//! * How an object sways is its own ([`Sway`], in [`crate::look::Look`], or in
//!   [`crate::copies::CopySettings`] for copies of one mesh).
//!
//! It's worked out for each corner as it's drawn (`wind.wgsl`), by the same
//! function for the picture, shadow maps and the depth ambient occlusion looks
//! at, so they agree. Only swaying surfaces' shaders have it. Light that's baked,
//! what things bump into and what's clicked in the editor stay as at rest.
//!
//! What changes each frame is the same for everything, so it's in one small
//! buffer every material has ([`WIND_BUFFER`]), written straight to the graphics
//! card: changing the materials would have thousands of copies looked at again.

use bevy::{
    asset::{load_internal_asset, weak_handle},
    ecs::{component::HookContext, world::DeferredWorld},
    math::{Affine3A, DVec2},
    platform::collections::{HashMap, HashSet},
    prelude::*,
    render::{
        primitives::Aabb,
        render_asset::RenderAssets,
        render_resource::BufferUsages,
        renderer::RenderQueue,
        storage::{GpuShaderStorageBuffer, ShaderStorageBuffer},
        view::VisibilitySystems,
        Extract, Render, RenderApp, RenderSet,
    },
    transform::TransformSystem,
};
use serde::{Deserialize, Serialize};

use super::{draw_mode::{DrawMode, ShowFlags}, sync_material_uniforms, time_of_day::EnvironmentNow, NosMaterial};
use crate::copies::world_box;

const SHADER: Handle<Shader> = weak_handle!("a3d95c17-6e42-4f0b-8d21-94be70c6f5a8");
/// What the shaders read of the wind, shared by every [`NosMaterial`]. Never
/// changed as an asset: materials would keep the old buffer.
pub(super) const WIND_BUFFER: Handle<ShaderStorageBuffer> = weak_handle!("5be20f7c-18a3-4c96-b7d4-2f61e08a9d33");

pub struct WindPlugin;

impl Plugin for WindPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "wind.wgsl", Shader::from_wgsl);
        let step = crate::settings::is_unattended().then_some(1.0 / 60.0);
        app.insert_resource(WindMotion { step, ..default() }).add_systems(
            PostUpdate,
            (
                blow,
                hold_swaying
                    .after(TransformSystem::TransformPropagate)
                    .after(VisibilitySystems::CalculateBounds)
                    .before(VisibilitySystems::CheckVisibility)
                    .before(sync_material_uniforms),
            ),
        );
        if let Some(mut buffers) = app.world_mut().get_resource_mut::<Assets<ShaderStorageBuffer>>() {
            let mut buffer = ShaderStorageBuffer::new(&[0; 32], default());
            // Written to every frame.
            buffer.buffer_description.usage |= BufferUsages::COPY_DST;
            buffers.insert(&WIND_BUFFER, buffer);
        }
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<Extracted>()
            .add_systems(ExtractSchedule, extract)
            .add_systems(Render, write.in_set(RenderSet::PrepareResources));
    }
}

// ---------------------------------------------------------------------------
// The level's wind
// ---------------------------------------------------------------------------

/// The most a wind's strength can be.
pub const MOST_WIND: f32 = 10.0;

/// A level's wind (Level Settings > Wind), the same everywhere. Only what's set
/// to sway shows it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wind {
    /// 0 is still air, 1 an ordinary wind, 3 a storm; at most [`MOST_WIND`].
    pub strength: f32,
    /// Where it blows to, in degrees as a compass seen from above: 0 is -Z, 90 +X.
    pub direction: f32,
}

impl Default for Wind {
    fn default() -> Self {
        Self { strength: 1.0, direction: 90.0 }
    }
}

impl Wind {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Its strength in range; something that isn't a number is still air.
    pub fn strength(&self) -> f32 {
        clamp_wind(self.strength)
    }

    /// Where it blows to: a unit vector, level.
    pub fn towards(&self) -> Vec3 {
        let turn = if self.direction.is_finite() { self.direction.to_radians() } else { 0.0 };
        Vec3::new(turn.sin(), 0.0, -turn.cos())
    }

    /// The direction in degrees of a vector, which needn't be level or a unit;
    /// `None` if it points nowhere, straight up or down, or isn't numbers.
    pub fn direction_of(towards: Vec3) -> Option<f32> {
        let level = towards.with_y(0.0).try_normalize()?;
        Some(level.x.atan2(-level.z).to_degrees())
    }
}

pub(crate) fn clamp_wind(strength: f32) -> f32 {
    // `max` first: it makes a NaN 0.
    strength.max(0.0).min(MOST_WIND)
}

/// Metres across a patch of gusts. As in `wind.wgsl`.
const GUST_SIZE: f64 = 7.0;
/// The pattern of gusts repeats after this many patches.
const GUSTS: f64 = 256.0;
/// Seconds after which the wind's clock starts again at 0.
const CLOCK: f64 = 3600.0;

/// How far the wind has come, kept up each frame. It stands still when the game's
/// time does.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct WindMotion {
    /// The wind as it's drawn now: none in views that show things at rest.
    shown: f32,
    towards: Vec2,
    clock: f64,
    travelled: DVec2,
    /// Seconds each frame counts for, whatever it took: so a run that takes a
    /// picture has the same one each time.
    pub step: Option<f64>,
}

impl WindMotion {
    /// As the shaders read it: `Wind` in `wind.wgsl`.
    fn numbers(&self) -> [f32; 8] {
        let [x, z] = self.travelled.as_vec2().to_array();
        [self.towards.x, self.towards.y, self.shown, self.clock as f32, x, z, 0.0, 0.0]
    }

    fn pass(&mut self, wind: &Wind, seconds: f64) {
        let towards = wind.towards();
        self.towards = Vec2::new(towards.x, towards.z);
        self.clock = (self.clock + seconds).rem_euclid(CLOCK);
        let gusts_per_second = 3.0 + 3.0 * wind.strength() as f64;
        let come = self.towards.as_dvec2() * gusts_per_second * seconds / GUST_SIZE;
        self.travelled = (self.travelled + come).rem_euclid(DVec2::splat(GUSTS));
    }
}

/// The wind goes on. Plants are shown at rest with Show > Wind off, and in the
/// view modes that draw what's at rest anyway: edges of triangles, what's solid.
fn blow(
    time: Res<Time>,
    env: EnvironmentNow,
    draw: Option<Res<DrawMode>>,
    show: Option<Res<ShowFlags>>,
    mut motion: ResMut<WindMotion>,
) {
    let passed = time.delta_secs_f64();
    let seconds = motion.step.filter(|_| passed > 0.0).unwrap_or(passed);
    motion.pass(&env.wind, seconds);
    let at_rest = draw.is_some_and(|draw| draw.wireframe() || *draw == DrawMode::Collision) || show.is_some_and(|show| !show.wind);
    motion.shown = if at_rest { 0.0 } else { env.wind.strength() };
}

#[derive(Resource, Default)]
struct Extracted([f32; 8]);

fn extract(motion: Extract<Res<WindMotion>>, mut extracted: ResMut<Extracted>) {
    extracted.0 = motion.numbers();
}

fn write(wind: Res<Extracted>, buffers: Res<RenderAssets<GpuShaderStorageBuffer>>, queue: Res<RenderQueue>) {
    if let Some(buffer) = buffers.get(&WIND_BUFFER) {
        let bytes: Vec<u8> = wind.0.iter().flat_map(|number| number.to_le_bytes()).collect();
        queue.write_buffer(&buffer.buffer, 0, &bytes);
    }
}

// ---------------------------------------------------------------------------
// What sways
// ---------------------------------------------------------------------------

/// The furthest something can sway, in metres, and the most swings a second.
pub const MOST_SWAY: f32 = 20.0;
pub const MOST_SWAY_SPEED: f32 = 5.0;

/// How something sways in the level's [`Wind`]: grass, a tree, a hanging sign.
/// Unreal: Simple Grass Wind in its material (its intensity, speed and weight).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sway {
    /// How far its top moves at most in a wind of strength 1, in metres; scaled
    /// with the object or copy. 0 doesn't sway.
    pub distance: f32,
    /// How often it swings back and forth, per second.
    pub speed: f32,
    /// Off: what's level with its origin or below stays put, and it moves more
    /// the higher up. On: as it's painted in Blender, in red (white has it too):
    /// black stays put.
    #[serde(skip_serializing_if = "is_off")]
    pub painted: bool,
}

fn is_off(switch: &bool) -> bool {
    !*switch
}

impl Default for Sway {
    fn default() -> Self {
        Self { distance: 0.0, speed: 0.5, painted: false }
    }
}

impl Sway {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether it sways at all.
    pub fn is_on(&self) -> bool {
        self.distance > 0.0
    }
}

/// How a [`NosMaterial`]'s surface sways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSway {
    pub sway: Sway,
    /// Filled in automatically ([`hold_swaying`]): where it's held, and how high
    /// its top is above that. Scaled by its object, but not by a copy.
    pub from: Vec3,
    pub height: f32,
    pub scale: f32,
    /// Copies with a sway of their own: each is held at its own origin and scaled by
    /// itself.
    pub copies: bool,
}

impl SurfaceSway {
    pub(crate) fn new(sway: Sway, copies: bool) -> Self {
        Self { sway, from: Vec3::ZERO, height: 1.0, scale: 1.0, copies }
    }

    /// As the shaders read it: `sway` and `sway_held` of the material.
    pub(super) fn packed(&self) -> [Vec4; 2] {
        let distance = self.sway.distance.max(0.0).min(MOST_SWAY) * self.scale;
        // Whole swings an hour, as the clock starts again then.
        let speed = (self.sway.speed.max(0.0).min(MOST_SWAY_SPEED) as f64 * CLOCK).round() / CLOCK;
        [Vec4::new(distance, speed as f32, self.height, if self.copies { 1.0 } else { 0.0 }), self.from.extend(0.0)]
    }
}

/// What a material's shader does for the wind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum SwayWeights {
    #[default]
    None,
    Height,
    Painted,
}

impl SwayWeights {
    pub(super) fn of(material: &NosMaterial) -> Self {
        match material.sway.filter(|surface| surface.sway.is_on()) {
            None => Self::None,
            Some(surface) if surface.sway.painted => Self::Painted,
            Some(_) => Self::Height,
        }
    }

    /// The shader's switches.
    pub(super) fn defs(self) -> &'static [&'static str] {
        match self {
            Self::None => &[],
            Self::Height => &["NOS_SWAY"],
            Self::Painted => &["NOS_SWAY", "NOS_SWAY_PAINTED"],
        }
    }
}

/// On a mesh that sways. Its bounds have room for how far it can, so it isn't
/// left out while a part of it still shows; they're put back as this goes.
#[derive(Component, Clone, Copy, Debug)]
#[component(on_replace = bounds_at_rest)]
pub struct Sways {
    sway: Sway,
    object: Entity,
    /// Of a copy with a sway of its own: its mesh's place in
    /// [`crate::copies::ModelCopies`]. Others are parts of the object.
    kind: Option<usize>,
    /// Its bounds at rest, once they have room.
    still: Option<Aabb>,
}

impl Sways {
    pub(crate) fn new(sway: Sway, object: Entity, kind: Option<usize>) -> Self {
        Self { sway, object, kind, still: None }
    }

    /// A mesh's bounds at rest: what light is baked by, and the editor shows.
    pub fn at_rest<'a>(sways: Option<&'a Self>, bounds: &'a Aabb) -> &'a Aabb {
        sways.and_then(|sways| sways.still.as_ref()).unwrap_or(bounds)
    }
}

fn bounds_at_rest(mut world: DeferredWorld, HookContext { entity, .. }: HookContext) {
    let Some(still) = world.get::<Sways>(entity).and_then(|sways| sways.still) else { return };
    if let Some(mut bounds) = world.get_mut::<Aabb>(entity) {
        *bounds = still;
    }
}

/// The strength there's room for in bounds: more than the wind's, in big steps, so
/// a storm rising doesn't change thousands of them each frame.
fn room_for(strength: f32) -> f32 {
    strength.max(1.0).log2().ceil().exp2()
}

/// Bounds with room for moving `level` metres any way along the ground, and `down`.
/// What's flat has no way back from the world, so what it needs along each side.
fn with_room(bounds: &Aabb, at: &Affine3A, level: f32, down: f32) -> Aabb {
    let sides = [at.matrix3.x_axis, at.matrix3.y_axis, at.matrix3.z_axis];
    // How far it goes along each of its own axes for a metre along the world's.
    let mut back = at.matrix3.inverse().transpose().to_cols_array_2d();
    if !back.iter().flatten().all(|part| part.is_finite()) {
        back = sides.map(|side| (side / side.length_squared().max(1e-12)).to_array());
    }
    let room = back.map(|[x, y, z]| level * x.hypot(z) + down * y.abs());
    Aabb { center: bounds.center, half_extents: bounds.half_extents + bevy::math::Vec3A::from_array(room) }
}

/// Where swaying things are held and how high they are, for their materials, and
/// room for it in their bounds: when they're placed, moved or set otherwise.
#[allow(clippy::type_complexity)]
pub(crate) fn hold_swaying(
    mut swaying: ParamSet<(
        Query<&Sways, Or<(Changed<Sways>, Changed<GlobalTransform>, Added<Aabb>, Changed<MeshMaterial3d<NosMaterial>>)>>,
        Query<(&mut Sways, &mut Aabb, &GlobalTransform, &MeshMaterial3d<NosMaterial>)>,
    )>,
    places: Query<&GlobalTransform>,
    env: EnvironmentNow,
    mut materials: ResMut<Assets<NosMaterial>>,
    mut had_room_for: Local<f32>,
) {
    let strength = room_for(env.wind.strength());
    let objects: HashSet<Entity> = swaying.p0().iter().map(|sways| sways.object).collect();
    let all = std::mem::replace(&mut *had_room_for, strength) != strength;
    if objects.is_empty() && !all {
        return;
    }
    let mut parts = swaying.p1();
    // How high each is: all parts of an object together, and of a copy, so a
    // trunk and its leaves bend as one.
    let mut tops: HashMap<(Entity, Option<usize>), f32> = HashMap::default();
    let whole = |sways: &Sways| {
        let at = places.get(sways.object).copied().unwrap_or_default();
        (at.translation(), largest_scale(&at.affine()))
    };
    for (mut sways, bounds, at, _) in &mut parts {
        if !all && !objects.contains(&sways.object) {
            continue;
        }
        let still = if bounds.is_added() { *bounds } else { sways.still.unwrap_or(*bounds) };
        // Not a change of it: that's what this follows.
        sways.bypass_change_detection().still = Some(still);
        let (_, high) = world_box(&still, at);
        let top = match sways.kind {
            Some(_) => (high.y - at.translation().y) / largest_scale(&at.affine()).max(1e-6),
            None => high.y - whole(&sways).0.y,
        };
        let highest = tops.entry((sways.object, sways.kind)).or_insert(0.01);
        *highest = highest.max(top);
    }
    let mut seen = HashSet::new();
    for (sways, mut bounds, at, material) in &mut parts {
        let (Some(height), Some(still)) = (tops.get(&(sways.object, sways.kind)).copied(), sways.still) else { continue };
        let (held, scale) = match sways.kind {
            Some(_) => (at.translation(), largest_scale(&at.affine())),
            None => whole(&sways),
        };
        let (low, high) = world_box(&still, at);
        let mut level = sways.sway.distance.min(MOST_SWAY) * scale * strength * 1.05;
        let mut down = 0.0;
        if !sways.sway.painted {
            let above = (high.y - held.y).max(0.0);
            level = level.min(0.8 * above);
            // Bending over, it goes down, but not below what holds it.
            down = (above - (above * above - level * level).sqrt()).min((low.y - held.y).max(0.0));
        }
        let room = with_room(&still, &at.affine(), level, down);
        if *bounds != room {
            *bounds = room;
        }
        if !seen.insert(material.0.id()) {
            continue;
        }
        let Some(surface) = materials.get(&material.0).and_then(|material| material.sway) else { continue };
        let now = match surface.copies {
            true => SurfaceSway { height, ..surface },
            false => SurfaceSway { from: held, height, scale, ..surface },
        };
        // Looked at first: `get_mut` alone marks the material changed.
        if now != surface {
            if let Some(material) = materials.get_mut(&material.0) {
                material.sway = Some(now);
            }
        }
    }
}

fn largest_scale(at: &Affine3A) -> f32 {
    let axes = at.matrix3;
    axes.x_axis.length().max(axes.y_axis.length()).max(axes.z_axis.length())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Vec3A;
    use crate::{
        level::{spawn_object, Shape},
        look::{Look, LookPlugin},
        render::NosEnvironment,
        testing::{solid, test_app_with},
    };

    #[test]
    fn directions_are_level_and_odd_ones_are_none() {
        for (degrees, towards) in [(0.0, Vec3::NEG_Z), (90.0, Vec3::X), (180.0, Vec3::Z), (-90.0, Vec3::NEG_X), (f32::NAN, Vec3::NEG_Z)] {
            let wind = Wind { direction: degrees, ..default() };
            assert!(wind.towards().abs_diff_eq(towards, 1e-6), "{degrees}");
        }
        assert!((Wind::direction_of(Vec3::new(3.0, 8.0, 0.0)).unwrap() - 90.0).abs() < 1e-4, "only its way along the ground");
        for nowhere in [Vec3::ZERO, Vec3::Y, Vec3::NAN, Vec3::INFINITY, Vec3::new(f32::NAN, 0.0, 1.0)] {
            assert_eq!(Wind::direction_of(nowhere), None, "{nowhere}");
        }
        for (strength, kept) in [(f32::NAN, 0.0), (-2.0, 0.0), (2.0, 2.0), (f32::INFINITY, MOST_WIND)] {
            assert_eq!(Wind { strength, ..default() }.strength(), kept);
        }
    }

    /// The shader gets numbers whatever is in a level file, and nothing grows
    /// without end.
    #[test]
    fn what_shaders_read_is_always_numbers() {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 1e30] {
            let mut motion = WindMotion { shown: Wind { strength: value, ..default() }.strength(), ..default() };
            for _ in 0..100 {
                motion.pass(&Wind { strength: value, direction: value }, 1000.0);
                let numbers = motion.numbers();
                assert!(numbers.iter().all(|n| n.is_finite()), "{value}: {numbers:?}");
                assert!((0.0..=CLOCK as f32).contains(&numbers[3]) && numbers[4..6].iter().all(|n| (0.0..=GUSTS as f32).contains(n)));
            }
            let sway = SurfaceSway::new(Sway { distance: value, speed: value, painted: false }, false);
            assert!(sway.packed().iter().all(|v| v.is_finite()), "{value}");
        }
        // Whole swings an hour.
        let speed = SurfaceSway::new(Sway { distance: 1.0, speed: 0.1234567, painted: false }, true).packed()[0].y as f64;
        assert!((speed * CLOCK - (speed * CLOCK).round()).abs() < 1e-3);
    }

    #[test]
    fn it_stands_still_with_the_games_time_and_counts_frames_when_asked_to() {
        let mut app = App::new();
        app.init_resource::<Time>().insert_resource(WindMotion::default()).init_resource::<NosEnvironment>().add_systems(Update, blow);
        let pass = |app: &mut App, seconds: f32| {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(seconds));
            app.update();
            app.world().resource::<WindMotion>().clock
        };
        assert!((pass(&mut app, 0.5) - 0.5).abs() < 1e-6);
        assert!((pass(&mut app, 0.0) - 0.5).abs() < 1e-6, "paused");
        app.world_mut().resource_mut::<WindMotion>().step = Some(0.25);
        assert!((pass(&mut app, 7.0) - 0.75).abs() < 1e-6, "however long the frame took");
        assert!((pass(&mut app, 0.0) - 0.75).abs() < 1e-6, "paused then too");
    }

    /// `wind.wgsl` has the same size of gusts, and says the same of how far it goes.
    #[test]
    fn the_shader_has_the_same_numbers() {
        let source = include_str!("wind.wgsl");
        assert!(source.contains(&format!("const GUST_SIZE: f32 = {GUST_SIZE:.1};")));
        // `hold_swaying` gives a twentieth more room than the distance: along it at
        // most all of it, across a fifth, so together 1.02.
        assert!(source.contains("let across = far * 0.2 * cos(turn);") && source.contains("0.75 * sin(turn) + 0.25 * sin("));
    }

    /// Whatever its parts' and its own turns and sizes make of it together.
    #[test]
    fn there_is_room_for_every_way_it_can_go() {
        let bounds = Aabb { center: Vec3A::ZERO, half_extents: Vec3A::new(0.5, 1.0, 0.25) };
        let turned = |by: Quat| Affine3A::from_rotation_translation(by, Vec3::new(1.0, 2.0, 3.0));
        for at in [
            Affine3A::IDENTITY,
            // A part turned inside an object that's stretched: sheared.
            Affine3A::from_scale(Vec3::new(4.0, 1.0, 1.0)) * turned(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)),
            Affine3A::from_scale(Vec3::new(1.0, 0.2, 3.0)) * turned(Quat::from_euler(EulerRot::YXZ, 0.4, 1.1, -0.7)),
        ] {
            let roomy = with_room(&bounds, &at, 0.6, 0.2);
            let back = at.inverse();
            let mut reached = Vec3A::ZERO;
            for step in 0..64 {
                let (sin, cos) = (step as f32 * std::f32::consts::TAU / 64.0).sin_cos();
                for down in [-0.2, 0.2] {
                    let moved = back.transform_vector3a(Vec3A::new(0.6 * cos, down, 0.6 * sin));
                    reached = reached.max(moved.abs());
                }
            }
            let room = roomy.half_extents - bounds.half_extents;
            assert!((room - reached).min_element() > -1e-3, "{at}: room {room}, it goes {reached}");
            assert!((room - reached * 1.01).max_element() < 1e-3, "{at}: no more than it needs");
        }
        let flat = with_room(&bounds, &Affine3A::from_scale(Vec3::new(1.0, 0.0, 1.0)), 0.6, 0.2);
        assert!(flat.half_extents.is_finite() && flat.half_extents.x >= 1.1);
    }

    fn swaying_post(app: &mut App, sway: Sway) -> Entity {
        let mut post = solid(Shape::Cuboid { size: [0.2, 3.0, 0.2] }, Transform::from_xyz(5.0, 1.5, 0.0).with_scale(Vec3::new(2.0, 1.0, 2.0)));
        post.look = Look { sway, ..default() };
        spawn_object(app.world_mut(), &post)
    }

    #[test]
    fn bounds_have_room_to_sway_and_go_back() {
        let mut app = test_app_with(60.0, LookPlugin);
        app.init_resource::<crate::bake::BakeCountdown>()
            .add_systems(PostUpdate, hold_swaying.after(TransformSystem::TransformPropagate).after(VisibilitySystems::CalculateBounds));
        let post = swaying_post(&mut app, Sway { distance: 0.5, speed: 0.5, painted: false });
        let half = |app: &App| Vec3::from(app.world().get::<Aabb>(post).unwrap().half_extents);
        let surface = |app: &App| {
            let material = &app.world().get::<MeshMaterial3d<NosMaterial>>(post).unwrap().0;
            app.world().resource::<Assets<NosMaterial>>().get(material).unwrap().sway
        };
        for _ in 0..3 {
            app.update();
        }
        let held = surface(&app).unwrap();
        assert!((held.height - 1.5).abs() < 1e-4 && held.from.abs_diff_eq(Vec3::new(5.0, 1.5, 0.0), 1e-5), "{held:?}");
        assert_eq!(held.scale, 2.0);
        // A metre and a bit in the world, its width being twice the mesh's.
        assert!(half(&app).abs_diff_eq(Vec3::new(0.1 + 0.525, 1.5, 0.1 + 0.525), 1e-4), "{}", half(&app));
        let post_now = app.world().entity(post);
        let still = Sways::at_rest(post_now.get::<Sways>(), post_now.get::<Aabb>().unwrap());
        assert!(Vec3::from(still.half_extents).abs_diff_eq(Vec3::new(0.1, 1.5, 0.1), 1e-6), "what the editor draws a box around");

        // Turned on its side (its own x up), the room is still along the ground.
        let up = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        app.world_mut().get_mut::<Transform>(post).unwrap().rotation = up;
        app.update();
        let turned = half(&app);
        assert!((turned.x - 0.1).abs() < 1e-3 && turned.y > 1.5 + 0.1, "{turned}");
        app.world_mut().get_mut::<Transform>(post).unwrap().rotation = Quat::IDENTITY;

        // A storm: more room, but the post can't go further than it's high.
        app.world_mut().resource_mut::<NosEnvironment>().wind.strength = 9.0;
        app.update();
        assert!((half(&app).x - (0.1 + 0.8 * 1.5 / 2.0)).abs() < 1e-4, "{}", half(&app));

        app.world_mut().entity_mut(post).remove::<Look>();
        app.update();
        app.update();
        assert!(half(&app).abs_diff_eq(Vec3::new(0.1, 1.5, 0.1), 1e-6), "as it was: {}", half(&app));
        assert!(surface(&app).is_none());
    }

    #[test]
    fn it_is_saved_only_when_set() {
        assert!(!ron::to_string(&Look { glow: true, ..default() }).unwrap().contains("sway"));
        let look = Look { sway: Sway { distance: 0.2, ..default() }, ..default() };
        let written = ron::to_string(&look).unwrap();
        assert!(written.contains("sway") && !written.contains("painted"), "{written}");
        assert_eq!(ron::from_str::<Look>(&written).unwrap(), look);

        let mut level = crate::level::EnvironmentData::default();
        assert!(!ron::to_string(&level).unwrap().contains("wind"));
        level.wind = Wind { strength: 2.0, direction: 45.0 };
        let written = ron::to_string(&level).unwrap();
        assert_eq!(ron::from_str::<crate::level::EnvironmentData>(&written).unwrap(), level);
        assert_eq!(NosEnvironment::from(&level).wind, level.wind);
        assert_eq!(crate::level::EnvironmentData::from(&NosEnvironment::from(&level)), level);
    }
}
