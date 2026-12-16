//! The Lighting Method (rule 6): how placed lights light surfaces, chosen like
//! Unreal's lighting methods in Project Settings > Rendering.
//!
//! * **Per-vertex lighting**, the default: the PS2 way. Light is baked into the
//!   static meshes' vertex colours ([`crate::bake`]), moving things get the baked
//!   light where they stand ([`crate::object_light`]), and up to eight dynamic
//!   lights and one spot light are added by [`NosMaterial`](super::NosMaterial)'s
//!   vertex shader.
//! * **Per-pixel lighting**: real-time lights, as Unreal 4's dynamic lighting.
//!   Every placed light, the flashlight ([`NosSpotLight`]), the level's sun and
//!   its ambient light become Bevy's own lights (`PointLight`, `SpotLight`,
//!   `DirectionalLight`, `AmbientLight`), and [`NosMaterial`](super::NosMaterial)
//!   lights each pixel with them (Bevy's physically based lighting), with the
//!   same textures, their sharp filtering, fog and colour levels.
//!
//! The method in use ([`ActiveLightingMethod`]) is the project's
//! ([`ProjectRendering::lighting_method`](crate::project::ProjectRendering)),
//! unless the level has its own (Level Settings,
//! [`NosEnvironment::lighting_method`]), unless something shows the other one
//! for a while to compare ([`LightingMethodOverride`]: the editor's viewport).
//! Only that method runs: in per-pixel there is no bake, no per-vertex light
//! and no light for moving things; in per-vertex there are no real-time lights.
//! The same level and the same placed lights work in both.

use std::f32::consts::PI;

use bevy::{prelude::*, render::camera::Exposure};
use serde::{Deserialize, Serialize};

use super::{LightHidden, NosEnvironment, NosPointLight, NosSpotLight};
use crate::project::ProjectSettings;

/// How placed lights light surfaces (rule 6). Unreal: Project Settings >
/// Rendering's lighting methods, overridden per level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect)]
pub enum LightingMethod {
    /// Lit at the corners of triangles and blended between them, with baked
    /// light and shadows: the PS2 way.
    #[default]
    PerVertex,
    /// Lit at each pixel by real-time lights.
    PerPixel,
}

impl LightingMethod {
    pub const ALL: [LightingMethod; 2] = [LightingMethod::PerVertex, LightingMethod::PerPixel];

    /// The name shown in the editor: a technical name, never an engine's
    /// brand name (rule 6).
    pub fn name(self) -> &'static str {
        match self {
            LightingMethod::PerVertex => "Per-vertex lighting",
            LightingMethod::PerPixel => "Per-pixel lighting",
        }
    }

    /// From its name or a short form, case, spaces and dashes ignored:
    /// "per-pixel", "PerPixel", "Per-pixel lighting".
    pub fn from_name(name: &str) -> Option<Self> {
        let plain: String = name.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        let plain = plain.trim_end_matches("lighting");
        match plain {
            "pervertex" | "vertex" => Some(LightingMethod::PerVertex),
            "perpixel" | "pixel" => Some(LightingMethod::PerPixel),
            _ => None,
        }
    }
}

/// A Lighting Method shown for a while over the level's and the project's, to
/// compare without changing either (the editor's viewport: View Mode >
/// Lighting Method). `None`: as they say.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LightingMethodOverride(pub Option<LightingMethod>);

/// The Lighting Method in use this frame: [`LightingMethodOverride`], else the
/// level's, else the project's ([`lighting_method_in_use`]).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActiveLightingMethod(pub LightingMethod);

/// Which method lights the picture: what's shown over everything to compare,
/// else the level's own, else the project's.
pub fn lighting_method_in_use(
    project: LightingMethod,
    level: Option<LightingMethod>,
    shown: Option<LightingMethod>,
) -> LightingMethod {
    shown.or(level).unwrap_or(project)
}

/// Run condition: the picture is lit per pixel.
pub fn per_pixel(method: Option<Res<ActiveLightingMethod>>) -> bool {
    method.is_some_and(|m| m.0 == LightingMethod::PerPixel)
}

/// Run condition: the picture is lit per vertex (also when nothing says).
pub fn per_vertex(method: Option<Res<ActiveLightingMethod>>) -> bool {
    !per_pixel(method)
}

pub struct LightingMethodPlugin;

impl Plugin for LightingMethodPlugin {
    fn build(&self, app: &mut App) {
        let project = app.world().get_resource::<ProjectSettings>().map_or_else(default, |p| p.rendering.lighting_method);
        app.init_resource::<LightingMethodOverride>()
            .insert_resource(ActiveLightingMethod(project))
            .init_resource::<AmbientBefore>()
            .register_type::<LightingMethod>()
            .add_systems(
                Update,
                (choose_lighting_method, light_per_pixel.run_if(per_pixel), end_per_pixel_lights.run_if(per_vertex))
                    .chain(),
            );
    }
}

fn choose_lighting_method(
    project: Option<Res<ProjectSettings>>,
    env: Res<NosEnvironment>,
    shown: Res<LightingMethodOverride>,
    mut active: ResMut<ActiveLightingMethod>,
) {
    let project = project.map_or_else(default, |p| p.rendering.lighting_method);
    active.set_if_neq(ActiveLightingMethod(lighting_method_in_use(project, env.lighting_method, shown.0)));
}

// ---------------------------------------------------------------------------
// Our lights as Bevy's
// ---------------------------------------------------------------------------

/// What Bevy's lights go through on their way to the picture: the cameras'
/// exposure (Bevy's default, which every camera of the engine has). Bevy's
/// lights are in lumens and lux; ours multiply a surface's colour.
fn exposure() -> f32 {
    Exposure::default().exposure()
}

/// How much of the surface's colour Bevy's ambient light gives back, about.
const AMBIENT_SHARE: f32 = 0.5;

/// Lumens of a Bevy light that lights a surface about as one of ours of
/// `intensity` and `range` does. Ours fade as (1 - distance / range)², Bevy's as
/// 1 / distance², so they're matched a third of the way out: nearer, Bevy's is
/// brighter, further dimmer, as a real lamp is.
pub fn lumens(intensity: f32, range: f32) -> f32 {
    let at = range / 3.0;
    let ours = (1.0 - at / range).powi(2);
    // Bevy: colour × (1 / π) × lumens / (4π) / distance² × exposure.
    intensity * ours * 4.0 * PI * PI * at * at / exposure()
}

/// Lux of Bevy's sun lighting a surface facing it as ours of `intensity` does.
pub fn sun_lux(intensity: f32) -> f32 {
    intensity * PI / exposure()
}

/// Bevy's ambient brightness for ours of `intensity`.
pub fn ambient_brightness(intensity: f32) -> f32 {
    intensity / (AMBIENT_SHARE * exposure())
}

/// Ours as Bevy's: a spot if it has an angle, else a point (a tube light, for
/// now, as a light at its middle as big as half its length).
fn real_time_light(light: &NosPointLight, hidden: bool) -> RealTimeLight {
    let intensity = if hidden { 0.0 } else { lumens(light.intensity, light.range) };
    let radius = light.length / 2.0;
    match light.angle {
        None => RealTimeLight::Point(PointLight { color: light.color, intensity, range: light.range, radius, ..default() }),
        Some(angle) => RealTimeLight::Spot(spot(light.color, intensity, light.range, angle)),
    }
}

/// A Bevy spot light with a soft edge, as ours: full from the middle to about
/// half its angle.
fn spot(color: Color, intensity: f32, range: f32, angle: f32) -> SpotLight {
    let outer = angle.to_radians().clamp(0.0, PI / 2.0);
    SpotLight { color, intensity, range, outer_angle: outer, inner_angle: outer * 0.5, ..default() }
}

enum RealTimeLight {
    Point(PointLight),
    Spot(SpotLight),
}

fn same_point(a: &PointLight, b: &PointLight) -> bool {
    a.color == b.color && a.intensity == b.intensity && a.range == b.range && a.radius == b.radius
}

fn same_spot(a: &SpotLight, b: &SpotLight) -> bool {
    a.color == b.color
        && a.intensity == b.intensity
        && a.range == b.range
        && a.outer_angle == b.outer_angle
        && a.inner_angle == b.inner_angle
}

/// The level's sun as a real-time light, made while lighting per pixel.
#[derive(Component)]
pub struct PerPixelSun;

/// Bevy's ambient light from before per-pixel lighting, put back after.
#[derive(Resource, Default)]
struct AmbientBefore(Option<AmbientLight>);

/// The sun shining along `direction`.
fn sun_transform(direction: Vec3) -> Transform {
    let direction = direction.try_normalize().unwrap_or(Vec3::NEG_Y);
    let up = if direction.cross(Vec3::Y).length_squared() < 1e-6 { Vec3::Z } else { Vec3::Y };
    Transform::IDENTITY.looking_to(direction, up)
}

/// Per-pixel lighting: every light of ours as a Bevy light on the same object,
/// kept up with them (colour, brightness, range, angle, switched off); the
/// level's sun and ambient light as Bevy's.
#[allow(clippy::type_complexity)]
fn light_per_pixel(
    mut commands: Commands,
    env: Res<NosEnvironment>,
    lamps: Query<(Entity, &NosPointLight, Has<LightHidden>, Option<&PointLight>, Option<&SpotLight>)>,
    spots: Query<(Entity, &NosSpotLight, Has<LightHidden>, Option<&SpotLight>), Without<NosPointLight>>,
    mut suns: Query<(Entity, &mut DirectionalLight, &mut Transform), With<PerPixelSun>>,
    ambient: Option<ResMut<AmbientLight>>,
    mut before: ResMut<AmbientBefore>,
) {
    for (entity, light, hidden, point, spot_now) in &lamps {
        match real_time_light(light, hidden) {
            RealTimeLight::Point(wanted) => {
                if !point.is_some_and(|p| same_point(p, &wanted)) {
                    commands.entity(entity).insert(wanted);
                }
                if spot_now.is_some() {
                    commands.entity(entity).remove::<SpotLight>();
                }
            }
            RealTimeLight::Spot(wanted) => {
                if !spot_now.is_some_and(|s| same_spot(s, &wanted)) {
                    commands.entity(entity).insert(wanted);
                }
                if point.is_some() {
                    commands.entity(entity).remove::<PointLight>();
                }
            }
        }
    }
    for (entity, light, hidden, now) in &spots {
        let intensity = if hidden { 0.0 } else { lumens(light.intensity, light.range) };
        let wanted = spot(light.color, intensity, light.range, light.angle);
        if !now.is_some_and(|s| same_spot(s, &wanted)) {
            commands.entity(entity).insert(wanted);
        }
    }

    let sun = (env.sun_intensity > 0.0).then(|| {
        let light = DirectionalLight { color: env.sun_color, illuminance: sun_lux(env.sun_intensity), ..default() };
        (light, sun_transform(env.sun_direction))
    });
    let mut have = suns.iter_mut();
    match (have.next(), sun) {
        (Some((_, mut light, mut transform)), Some((wanted, place))) => {
            if light.color != wanted.color || light.illuminance != wanted.illuminance {
                *light = wanted;
            }
            transform.set_if_neq(place);
        }
        (None, Some((wanted, place))) => {
            commands.spawn((Name::new("Sun (per-pixel lighting)"), PerPixelSun, wanted, place));
        }
        (Some((entity, ..)), None) => commands.entity(entity).despawn(),
        (None, None) => {}
    }
    for (entity, ..) in have {
        commands.entity(entity).despawn();
    }

    if let Some(mut ambient) = ambient {
        if before.0.is_none() {
            before.0 = Some(ambient.clone());
        }
        let brightness = ambient_brightness(env.ambient_intensity);
        if ambient.color != env.ambient_color || ambient.brightness != brightness {
            ambient.color = env.ambient_color;
            ambient.brightness = brightness;
        }
    }
}

/// Per-vertex lighting: no real-time lights left, Bevy's ambient light as it
/// was.
#[allow(clippy::type_complexity)]
fn end_per_pixel_lights(
    mut commands: Commands,
    lights: Query<Entity, (Or<(With<PointLight>, With<SpotLight>)>, Or<(With<NosPointLight>, With<NosSpotLight>)>)>,
    suns: Query<Entity, With<PerPixelSun>>,
    ambient: Option<ResMut<AmbientLight>>,
    mut before: ResMut<AmbientBefore>,
) {
    for entity in &lights {
        commands.entity(entity).remove::<(PointLight, SpotLight)>();
    }
    for entity in &suns {
        commands.entity(entity).despawn();
    }
    if let (Some(mut ambient), Some(was)) = (ambient, before.0.take()) {
        *ambient = was;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_viewport_wins_then_the_level_then_the_project() {
        use LightingMethod::*;
        assert_eq!(lighting_method_in_use(PerVertex, None, None), PerVertex);
        assert_eq!(lighting_method_in_use(PerPixel, None, None), PerPixel, "the project's");
        assert_eq!(lighting_method_in_use(PerPixel, Some(PerVertex), None), PerVertex, "the level's own");
        assert_eq!(lighting_method_in_use(PerVertex, Some(PerVertex), Some(PerPixel)), PerPixel, "shown to compare");
        assert_eq!(LightingMethod::default(), PerVertex, "the PS2 way by default");

        for method in LightingMethod::ALL {
            assert_eq!(LightingMethod::from_name(method.name()), Some(method));
        }
        assert_eq!(LightingMethod::from_name("per-pixel"), Some(PerPixel));
        assert_eq!(LightingMethod::from_name("PerVertex"), Some(PerVertex));
        assert_eq!(LightingMethod::from_name("lumen"), None);
    }

    /// About what Bevy's physically based lighting gives a white wall facing a
    /// light `distance` away: colour × (1 / π) × candela / distance² × exposure.
    fn bevy_at(lumens: f32, distance: f32) -> f32 {
        lumens / (4.0 * PI) / PI / (distance * distance) * exposure()
    }

    #[test]
    fn a_real_time_light_is_about_as_bright_as_ours() {
        let (intensity, range) = (1.5, 9.0);
        let ours = |distance: f32| intensity * (1.0 - distance / range).powi(2);
        let bevy = lumens(intensity, range);
        assert!((bevy_at(bevy, 3.0) - ours(3.0)).abs() < 1e-3, "the same a third of the way out");
        assert!(bevy_at(bevy, 1.0) > ours(1.0), "brighter near it");
        assert!(bevy_at(bevy, 6.0) < ours(6.0) * 1.2, "not much brighter further out");
        assert!((lumens(3.0, range) - 2.0 * bevy).abs() < 1.0, "twice the intensity, twice the light");

        // The sun: colour × (1 / π) × lux × exposure, facing it.
        assert!((sun_lux(0.8) / PI * exposure() - 0.8).abs() < 1e-4);
        assert!((ambient_brightness(0.3) * AMBIENT_SHARE * exposure() - 0.3).abs() < 1e-4);
    }

    fn app(method: LightingMethod) -> App {
        let mut app = App::new();
        let mut project = ProjectSettings::default();
        project.rendering.lighting_method = method;
        app.add_plugins(MinimalPlugins)
            .insert_resource(project)
            .insert_resource(NosEnvironment { sun_intensity: 0.6, ambient_intensity: 0.2, ..default() })
            .insert_resource(AmbientLight::default())
            .add_plugins(LightingMethodPlugin);
        app
    }

    #[test]
    fn per_pixel_lights_with_real_time_lights_and_per_vertex_without() {
        let mut app = app(LightingMethod::PerPixel);
        let world = app.world_mut();
        let bulb = world.spawn(NosPointLight { intensity: 2.0, range: 6.0, ..default() }).id();
        let tube = world.spawn(NosPointLight { length: 1.2, ..default() }).id();
        let spot_lamp = world.spawn(NosPointLight { angle: Some(30.0), ..default() }).id();
        let off = world.spawn((NosPointLight::default(), LightHidden)).id();
        let torch = world.spawn(NosSpotLight::default()).id();
        app.update();

        let world = app.world();
        assert_eq!(world.resource::<ActiveLightingMethod>().0, LightingMethod::PerPixel);
        let point = world.get::<PointLight>(bulb).expect("a placed light, lit in real time");
        assert_eq!((point.intensity, point.range), (lumens(2.0, 6.0), 6.0));
        assert_eq!(world.get::<PointLight>(tube).unwrap().radius, 0.6, "a tube's middle, half its length big");
        let spot_light = world.get::<SpotLight>(spot_lamp).expect("a placed spot light");
        assert!((spot_light.outer_angle - 30f32.to_radians()).abs() < 1e-5);
        assert!(world.get::<PointLight>(spot_lamp).is_none());
        assert_eq!(world.get::<PointLight>(off).unwrap().intensity, 0.0, "switched off by game code");
        assert!(world.get::<SpotLight>(torch).is_some(), "the flashlight too");
        let mut suns = app.world_mut().query_filtered::<&DirectionalLight, With<PerPixelSun>>();
        let suns: Vec<f32> = suns.iter(app.world()).map(|s| s.illuminance).collect();
        assert_eq!(suns, [sun_lux(0.6)], "the level's sun");
        assert_eq!(app.world().resource::<AmbientLight>().brightness, ambient_brightness(0.2));

        // A light changed while playing follows; nothing is inserted again
        // when nothing changed.
        app.world_mut().get_mut::<NosPointLight>(bulb).unwrap().intensity = 1.0;
        app.update();
        assert_eq!(app.world().get::<PointLight>(bulb).unwrap().intensity, lumens(1.0, 6.0));
        let tick = app.world().entity(tube).get_ref::<PointLight>().unwrap().last_changed();
        app.update();
        assert_eq!(app.world().entity(tube).get_ref::<PointLight>().unwrap().last_changed(), tick);

        // The level asks for per-vertex: none of them left, the ambient light as
        // it was.
        app.world_mut().resource_mut::<NosEnvironment>().lighting_method = Some(LightingMethod::PerVertex);
        app.update();
        let world = app.world_mut();
        assert_eq!(world.resource::<ActiveLightingMethod>().0, LightingMethod::PerVertex);
        assert_eq!(world.query::<&PointLight>().iter(world).count(), 0);
        assert_eq!(world.query::<&SpotLight>().iter(world).count(), 0);
        assert_eq!(world.query::<&PerPixelSun>().iter(world).count(), 0);
        assert_eq!(world.resource::<AmbientLight>().brightness, AmbientLight::default().brightness);
        assert!(world.get::<NosPointLight>(bulb).is_some(), "our lights stay");
    }

    #[test]
    fn per_vertex_makes_no_real_time_lights() {
        let mut app = app(LightingMethod::PerVertex);
        app.world_mut().spawn(NosPointLight::default());
        app.world_mut().spawn(NosSpotLight::default());
        app.update();
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&PointLight>().iter(world).count(), 0);
        assert_eq!(world.query::<&SpotLight>().iter(world).count(), 0);
        assert_eq!(world.query::<&DirectionalLight>().iter(world).count(), 0);
        assert_eq!(world.resource::<AmbientLight>().brightness, AmbientLight::default().brightness, "untouched");

        // Shown per pixel for a moment (the editor's viewport), then not.
        world.resource_mut::<LightingMethodOverride>().0 = Some(LightingMethod::PerPixel);
        app.update();
        assert_eq!(app.world().resource::<ActiveLightingMethod>().0, LightingMethod::PerPixel);
        assert_eq!(app.world_mut().query::<&PointLight>().iter(app.world()).count(), 1);
        app.world_mut().resource_mut::<LightingMethodOverride>().0 = None;
        app.update();
        assert_eq!(app.world_mut().query::<&PointLight>().iter(app.world()).count(), 0);
    }
}
