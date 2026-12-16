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
//!   same textures, their sharp filtering, fog and colour levels, and a model's
//!   normal and roughness / metal maps. A tube light is a row of lights along
//!   its length ([`TubeLightPart`]). Lights whose Shadows are on cast real-time
//!   shadows, drawn as the project's [`ShadowQuality`] says (tube lights not
//!   yet: see [`real_time_light`]).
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

use bevy::{
    pbr::{DirectionalLightShadowMap, NotShadowCaster, PointLightShadowMap, ShadowFilteringMethod},
    prelude::*,
    render::camera::Exposure,
};
use serde::{Deserialize, Serialize};

use super::{LightHidden, NosEnvironment, NosMaterial, NosPointLight, NosSpotLight};
use crate::{project::ProjectSettings, shadows::Effect};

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

/// How real-time shadows are drawn when lit per pixel: Project Settings >
/// Rendering > Shadow Quality (Unreal: the shadow quality scalability group and
/// `r.Shadow.MaxResolution`; Unity: Quality > Shadow Resolution). Which lights
/// cast them is each light's own Shadows switch. Per-vertex lighting's baked
/// shadows don't change with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Reflect)]
pub enum ShadowQuality {
    /// No real-time shadows: light goes through walls, the cheapest.
    Off,
    /// Small shadow maps with hard edges.
    Low,
    /// Bevy's own sizes, soft edges.
    #[default]
    Medium,
    /// Twice the detail of Medium, four times the memory.
    High,
}

impl ShadowQuality {
    pub const ALL: [ShadowQuality; 4] = [ShadowQuality::Off, ShadowQuality::Low, ShadowQuality::Medium, ShadowQuality::High];

    /// The name shown in the editor.
    pub fn name(self) -> &'static str {
        match self {
            ShadowQuality::Off => "Off",
            ShadowQuality::Low => "Low",
            ShadowQuality::Medium => "Medium",
            ShadowQuality::High => "High",
        }
    }

    /// Whether lights cast real-time shadows at all.
    pub fn casts(self) -> bool {
        self != ShadowQuality::Off
    }

    /// Pixels along each side of the six pictures of a point light's shadow
    /// map (a cube map): 512, 1024 (Bevy's default) or 2048.
    pub fn point_map_size(self) -> usize {
        match self {
            ShadowQuality::Off | ShadowQuality::Low => 512,
            ShadowQuality::Medium => 1024,
            ShadowQuality::High => 2048,
        }
    }

    /// Pixels along each side of a spot light's shadow map (Bevy's spot lights
    /// use its directional lights' size): 1024, 2048 (Bevy's default) or 4096.
    pub fn spot_map_size(self) -> usize {
        self.point_map_size() * 2
    }

    /// How a shadow's edge is smoothed: Low reads the shadow map once
    /// (hard, stair-stepped edges), the others blur it (Bevy's default).
    pub fn filtering(self) -> ShadowFilteringMethod {
        match self {
            ShadowQuality::Off | ShadowQuality::Low => ShadowFilteringMethod::Hardware2x2,
            ShadowQuality::Medium | ShadowQuality::High => ShadowFilteringMethod::Gaussian,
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
            .register_type::<ShadowQuality>()
            .add_systems(
                Update,
                (
                    choose_lighting_method,
                    (light_per_pixel, light_tubes_per_pixel, follow_shadow_quality, see_through_casts_no_shadow)
                        .run_if(per_pixel),
                    end_per_pixel_lights.run_if(per_vertex),
                )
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

/// How much of the surface's colour Bevy's ambient light gives back: its
/// `EnvBRDFApprox` for a fully rough surface (0.452, whichever way it's seen).
const AMBIENT_SHARE: f32 = 0.452;

/// Lit per pixel, the share of each placed light that comes back from the room
/// around it, whichever way a surface faces: a stand-in for the light bounced
/// off walls and floors that per-vertex lighting's bake works out (one bounce,
/// [`crate::bake`]) and real-time lights don't. Without it, whatever faces away
/// from a lamp is black (the front of a sofa under a sign on the wall). Unreal
/// gives such light from Lumen or baked indirect light; Bevy has neither
/// without a bake, so the shader adds it ([`bounced_light`]). Point lights only:
/// a spot's bounce is where its beam lands, not around it. Fades with distance
/// as ours do, so the same in both methods.
pub const BOUNCED_LIGHT: f32 = 0.2;

/// How much light a surface gets back from the room at `distance` from one of
/// Bevy's point lights of `lumens` and `range`, as the per-pixel shader works it
/// out from the light's own numbers (colour × lumens / 4π, and 1 / range²):
/// [`BOUNCED_LIGHT`] of ours (intensity × (1 - distance / range)²), the light a
/// white surface facing ours gets.
pub fn bounced_light(lumens: f32, range: f32, distance: f32) -> f32 {
    let (candela, inverse_square_range) = (lumens / (4.0 * PI), 1.0 / (range * range));
    let fade = (1.0 - distance * inverse_square_range.sqrt()).max(0.0);
    // Ours a third of the way out is 4/9 of its intensity; Bevy's there is
    // candela / (π (range / 3)²) through the exposure ([`lumens`]): 81/4.
    BOUNCED_LIGHT * candela / PI * fade * fade * inverse_square_range * (81.0 / 4.0) * exposure()
}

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

/// How far apart the lights of a tube light are, about, when lit per pixel.
pub const TUBE_LIGHT_SPACING: f32 = 0.25;
/// The most lights a tube light is made of when lit per pixel.
pub const MAX_TUBE_LIGHT_PARTS: usize = 12;

/// How many real-time lights stand in for a tube light `length` metres long:
/// one every [`TUBE_LIGHT_SPACING`] or so, at least one, at most
/// [`MAX_TUBE_LIGHT_PARTS`]. Unreal lights a point light with a Source Length
/// as one capsule-shaped light; Bevy has none, so a row of them.
pub fn tube_light_parts(length: f32) -> usize {
    let count = (length.max(0.0) / TUBE_LIGHT_SPACING).ceil();
    (count as usize).clamp(1, MAX_TUBE_LIGHT_PARTS)
}

/// Where part `index` of `parts` sits along a tube `length` long, from its
/// middle: in the middle of its share of the tube.
pub fn tube_light_part_offset(length: f32, parts: usize, index: usize) -> f32 {
    let share = length / parts.max(1) as f32;
    -length / 2.0 + share * (index as f32 + 0.5)
}

/// Ours as Bevy's: a spot if it has an angle, else a point; `share` of its
/// light (a part of a tube light), as big as that part's piece of the tube.
/// It casts shadows when its Shadows are on, it's shown and `quality` draws
/// any (a light switched off draws no shadow maps), except a
/// part of a tube light: a shadow map for each of its up to
/// [`MAX_TUBE_LIGHT_PARTS`] lights would cost six pictures apiece, and one
/// for the middle part alone would shadow only its share. (Unreal shadows a
/// tube from its middle for all of it; that needs our own light loop in the
/// per-pixel shader, roadmap item 28.)
fn real_time_light(light: &NosPointLight, hidden: bool, share: usize, quality: ShadowQuality) -> RealTimeLight {
    let share = share.max(1);
    let intensity = if hidden { 0.0 } else { lumens(light.intensity, light.range) / share as f32 };
    let radius = light.length / share as f32 / 2.0;
    let shadows = light.shadows && !hidden && quality.casts() && share == 1;
    match light.angle {
        None => RealTimeLight::Point(PointLight {
            color: light.color,
            intensity,
            range: light.range,
            radius,
            shadows_enabled: shadows,
            ..default()
        }),
        Some(angle) => RealTimeLight::Spot(spot(light.color, intensity, light.range, angle, shadows)),
    }
}

/// A Bevy spot light with a soft edge, as ours: full from the middle to about
/// half its angle.
fn spot(color: Color, intensity: f32, range: f32, angle: f32, shadows: bool) -> SpotLight {
    let outer = angle.to_radians().clamp(0.0, PI / 2.0);
    SpotLight { color, intensity, range, outer_angle: outer, inner_angle: outer * 0.5, shadows_enabled: shadows, ..default() }
}

enum RealTimeLight {
    Point(PointLight),
    Spot(SpotLight),
}

fn same_point(a: &PointLight, b: &PointLight) -> bool {
    a.color == b.color
        && a.intensity == b.intensity
        && a.range == b.range
        && a.radius == b.radius
        && a.shadows_enabled == b.shadows_enabled
}

fn same_spot(a: &SpotLight, b: &SpotLight) -> bool {
    a.color == b.color
        && a.intensity == b.intensity
        && a.range == b.range
        && a.outer_angle == b.outer_angle
        && a.inner_angle == b.inner_angle
        && a.shadows_enabled == b.shadows_enabled
}

/// The project's shadow quality (Medium without a project).
fn shadow_quality(project: Option<&ProjectSettings>) -> ShadowQuality {
    project.map_or_else(default, |p| p.rendering.shadow_quality)
}

/// The level's sun as a real-time light, made while lighting per pixel.
#[derive(Component)]
pub struct PerPixelSun;

/// One of the row of real-time lights a tube light ([`NosPointLight`] with a
/// `length`) is made of while lit per pixel: it follows `light`, `index` from
/// one end. Not an object of the level ([`Effect`]); gone with the light, or
/// when lit per vertex.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Effect)]
pub struct TubeLightPart {
    pub light: Entity,
    pub index: usize,
}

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
    project: Option<Res<ProjectSettings>>,
    lamps: Query<(Entity, &NosPointLight, Has<LightHidden>, Option<&PointLight>, Option<&SpotLight>)>,
    spots: Query<(Entity, &NosSpotLight, Has<LightHidden>, Option<&SpotLight>), Without<NosPointLight>>,
    mut suns: Query<(Entity, &mut DirectionalLight, &mut Transform), With<PerPixelSun>>,
    ambient: Option<ResMut<AmbientLight>>,
    mut before: ResMut<AmbientBefore>,
) {
    let quality = shadow_quality(project.as_deref());
    for (entity, light, hidden, point, spot_now) in &lamps {
        if tube_light_parts(light.length) > 1 {
            // A row of lights instead ([`light_tubes_per_pixel`]).
            if point.is_some() {
                commands.entity(entity).remove::<PointLight>();
            }
            if spot_now.is_some() {
                commands.entity(entity).remove::<SpotLight>();
            }
            continue;
        }
        match real_time_light(light, hidden, 1, quality) {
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
        let wanted = spot(light.color, intensity, light.range, light.angle, light.shadows && !hidden && quality.casts());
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

/// Per-pixel lighting: a tube light as a row of lights along its length
/// ([`tube_light_parts`]), sharing its light, each following it.
#[allow(clippy::type_complexity)]
fn light_tubes_per_pixel(
    mut commands: Commands,
    project: Option<Res<ProjectSettings>>,
    tubes: Query<(Entity, &NosPointLight, Has<LightHidden>, &GlobalTransform, &InheritedVisibility)>,
    mut parts: Query<(
        Entity,
        &TubeLightPart,
        Option<&mut PointLight>,
        Option<&mut SpotLight>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let mut have: std::collections::HashMap<(Entity, usize), Entity> =
        parts.iter().map(|(entity, part, ..)| ((part.light, part.index), entity)).collect();
    for (light_entity, light, hidden, global, visible) in &tubes {
        let count = tube_light_parts(light.length);
        if count < 2 {
            continue;
        }
        let (_, rotation, middle) = global.to_scale_rotation_translation();
        let shown = if visible.get() { Visibility::Inherited } else { Visibility::Hidden };
        for index in 0..count {
            let offset = tube_light_part_offset(light.length, count, index);
            let place = Transform { translation: middle + rotation * Vec3::X * offset, rotation, ..default() };
            let wanted = real_time_light(light, hidden, count, shadow_quality(project.as_deref()));
            let Some(part_entity) = have.remove(&(light_entity, index)) else {
                let part = TubeLightPart { light: light_entity, index };
                let mut made = commands.spawn((Name::new("Tube light part (per-pixel lighting)"), part, place, shown));
                match wanted {
                    RealTimeLight::Point(point) => made.insert(point),
                    RealTimeLight::Spot(spot) => made.insert(spot),
                };
                continue;
            };
            let Ok((_, _, point, spot_now, mut transform, mut visibility)) = parts.get_mut(part_entity) else { continue };
            transform.set_if_neq(place);
            visibility.set_if_neq(shown);
            match wanted {
                RealTimeLight::Point(wanted) => match point {
                    Some(point) if same_point(&point, &wanted) => {}
                    Some(mut point) => *point = wanted,
                    None => {
                        commands.entity(part_entity).remove::<SpotLight>().insert(wanted);
                    }
                },
                RealTimeLight::Spot(wanted) => match spot_now {
                    Some(spot_now) if same_spot(&spot_now, &wanted) => {}
                    Some(mut spot_now) => *spot_now = wanted,
                    None => {
                        commands.entity(part_entity).remove::<PointLight>().insert(wanted);
                    }
                },
            }
        }
    }
    // Lights gone, shorter, or no longer tubes.
    for entity in have.into_values() {
        commands.entity(entity).despawn();
    }
}

/// Per-pixel lighting: shadow maps as big, and their edges as smooth, as the
/// project's [`ShadowQuality`] says, for every 3D camera.
fn follow_shadow_quality(
    mut commands: Commands,
    project: Option<Res<ProjectSettings>>,
    point_maps: Option<ResMut<PointLightShadowMap>>,
    spot_maps: Option<ResMut<DirectionalLightShadowMap>>,
    cameras: Query<(Entity, Option<&ShadowFilteringMethod>), With<Camera3d>>,
) {
    let quality = shadow_quality(project.as_deref());
    if let Some(mut maps) = point_maps.filter(|m| m.size != quality.point_map_size()) {
        maps.size = quality.point_map_size();
    }
    if let Some(mut maps) = spot_maps.filter(|m| m.size != quality.spot_map_size()) {
        maps.size = quality.spot_map_size();
    }
    for (camera, filtering) in &cameras {
        if filtering != Some(&quality.filtering()) {
            commands.entity(camera).insert(quality.filtering());
        }
    }
}

/// A see-through surface (any [`NosMaterial`] that isn't opaque: glass, glows,
/// particles, blob shadows, fading things) given [`NotShadowCaster`] by
/// [`see_through_casts_no_shadow`], so it's taken away again if it turns
/// opaque. One given `NotShadowCaster` by anything else keeps it.
#[derive(Component)]
pub struct SeeThroughCastsNoShadow;

/// Per-pixel lighting: see-through surfaces cast no shadows (Bevy would draw
/// them solid into the shadow maps). Masked ones (cut-outs) neither, until a
/// shadow shader reads their texture.
#[allow(clippy::type_complexity)]
fn see_through_casts_no_shadow(
    mut commands: Commands,
    materials: Option<Res<Assets<NosMaterial>>>,
    surfaces: Query<(Entity, &MeshMaterial3d<NosMaterial>, Has<NotShadowCaster>, Has<SeeThroughCastsNoShadow>)>,
) {
    let Some(materials) = materials else { return };
    for (entity, material, casts_none, ours) in &surfaces {
        let Some(material) = materials.get(&material.0) else { continue };
        let see_through = material.alpha_mode != AlphaMode::Opaque;
        if see_through && !casts_none {
            commands.entity(entity).insert((NotShadowCaster, SeeThroughCastsNoShadow));
        } else if !see_through && ours {
            commands.entity(entity).remove::<(NotShadowCaster, SeeThroughCastsNoShadow)>();
        }
    }
}

/// Per-vertex lighting: no real-time lights left, Bevy's ambient light as it
/// was.
#[allow(clippy::type_complexity)]
fn end_per_pixel_lights(
    mut commands: Commands,
    lights: Query<Entity, (Or<(With<PointLight>, With<SpotLight>)>, Or<(With<NosPointLight>, With<NosSpotLight>)>)>,
    made: Query<Entity, Or<(With<PerPixelSun>, With<TubeLightPart>)>>,
    ambient: Option<ResMut<AmbientLight>>,
    mut before: ResMut<AmbientBefore>,
) {
    for entity in &lights {
        commands.entity(entity).remove::<(PointLight, SpotLight)>();
    }
    for entity in &made {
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

    /// Bevy's ambient light on a fully rough surface: its `F_AB` and
    /// `EnvBRDFApprox` (`pbr_lighting.wgsl`), which [`AMBIENT_SHARE`] is.
    #[test]
    fn ambient_share_is_what_bevy_gives_back() {
        for n_dot_v in [0.1_f32, 0.5, 1.0] {
            let (c0, c1) = (Vec4::new(-1.0, -0.0275, -0.572, 0.022), Vec4::new(1.0, 0.0425, 1.04, -0.04));
            let r = c0 * 1.0 + c1;
            let a004 = (r.x * r.x).min((-9.28 * n_dot_v).exp2()) * r.x + r.y;
            let (scale, bias) = (-1.04 * a004 + r.z, 1.04 * a004 + r.w);
            let white = scale + bias;
            assert!((white - AMBIENT_SHARE).abs() < 0.005, "{white} at {n_dot_v}");
        }
    }

    #[test]
    fn bounced_light_is_a_share_of_ours_from_all_around() {
        let (intensity, range) = (2.0, 6.0);
        let bevy = lumens(intensity, range);
        for distance in [0.0, 1.0, 2.0, 4.5] {
            let ours = intensity * (1.0 - distance / range).powi(2);
            assert!((bounced_light(bevy, range, distance) - BOUNCED_LIGHT * ours).abs() < 1e-4, "at {distance} m");
        }
        assert_eq!(bounced_light(bevy, range, range + 1.0), 0.0, "none past its range");
        assert!(BOUNCED_LIGHT > 0.0 && BOUNCED_LIGHT < 1.0, "less than the light itself");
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
        let tube = world.spawn(NosPointLight { length: 0.2, ..default() }).id();
        let spot_lamp = world.spawn(NosPointLight { angle: Some(30.0), ..default() }).id();
        let off = world.spawn((NosPointLight::default(), LightHidden)).id();
        let torch = world.spawn(NosSpotLight::default()).id();
        app.update();

        let world = app.world();
        assert_eq!(world.resource::<ActiveLightingMethod>().0, LightingMethod::PerPixel);
        let point = world.get::<PointLight>(bulb).expect("a placed light, lit in real time");
        assert_eq!((point.intensity, point.range), (lumens(2.0, 6.0), 6.0));
        assert_eq!(world.get::<PointLight>(tube).unwrap().radius, 0.1, "a short tube: one light, half its length big");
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
    fn a_tube_light_is_a_row_of_lights_sharing_its_light() {
        assert_eq!(tube_light_parts(0.0), 1, "a bulb");
        assert_eq!(tube_light_parts(0.2), 1, "too short to split");
        assert_eq!(tube_light_parts(1.2), 5);
        assert_eq!(tube_light_parts(2.6), 11, "the length of a bedroom wall's neon");
        assert_eq!(tube_light_parts(20.0), MAX_TUBE_LIGHT_PARTS);
        let offsets: Vec<f32> = (0..3).map(|i| tube_light_part_offset(1.2, 3, i)).collect();
        assert!(offsets.iter().zip([-0.4, 0.0, 0.4]).all(|(a, b)| (a - b).abs() < 1e-6), "{offsets:?}");

        let mut app = app(LightingMethod::PerPixel);
        let turned = Transform::from_xyz(1.0, 2.0, 3.0).with_rotation(Quat::from_rotation_y(PI / 2.0));
        let shown = (GlobalTransform::from(turned), InheritedVisibility::VISIBLE);
        let light = NosPointLight { intensity: 3.0, range: 4.2, length: 2.6, ..default() };
        let tube = app.world_mut().spawn((light, turned, shown)).id();
        app.update();

        let parts = |app: &mut App| {
            let world = app.world_mut();
            let mut parts: Vec<_> = world
                .query::<(&TubeLightPart, &PointLight, &Transform, &Visibility)>()
                .iter(world)
                .map(|(part, point, place, shown)| (*part, point.clone(), *place, *shown))
                .collect();
            parts.sort_by_key(|(part, ..)| part.index);
            parts
        };
        let row = parts(&mut app);
        assert!(app.world().get::<PointLight>(tube).is_none(), "not one light at its middle");
        assert_eq!(row.len(), 11);
        assert!(row.iter().all(|(part, ..)| part.light == tube));
        let total: f32 = row.iter().map(|(_, point, ..)| point.intensity).sum();
        assert!((total - lumens(3.0, 4.2)).abs() < 1e-2, "the same light in all, split: {total}");
        assert!(row.iter().all(|(_, point, ..)| point.range == 4.2 && (point.radius - 2.6 / 22.0).abs() < 1e-6));
        // Along the light's own X axis, turned with it: the world's -Z here.
        let ends = (row[0].2.translation, row[10].2.translation);
        let half = tube_light_part_offset(2.6, 11, 10);
        assert!(ends.0.abs_diff_eq(Vec3::new(1.0, 2.0, 3.0 + half), 1e-4), "{ends:?}");
        assert!(ends.1.abs_diff_eq(Vec3::new(1.0, 2.0, 3.0 - half), 1e-4), "{ends:?}");
        assert!(row.iter().all(|(.., shown)| *shown == Visibility::Inherited));

        // Switched off by game code, hidden, then shorter: the row follows.
        app.world_mut().entity_mut(tube).insert(LightHidden);
        app.update();
        assert!(parts(&mut app).iter().all(|(_, point, ..)| point.intensity == 0.0));
        app.world_mut().entity_mut(tube).remove::<LightHidden>().insert(InheritedVisibility::HIDDEN);
        app.update();
        assert!(parts(&mut app).iter().all(|(.., shown)| *shown == Visibility::Hidden));
        app.world_mut().get_mut::<NosPointLight>(tube).unwrap().length = 1.2;
        app.update();
        assert_eq!(parts(&mut app).len(), 5);

        // Nothing changes when nothing did.
        let first = app.world_mut().query_filtered::<Entity, With<TubeLightPart>>().iter(app.world()).next().unwrap();
        let changed = app.world().entity(first).get_ref::<PointLight>().unwrap().last_changed();
        app.update();
        assert_eq!(app.world().entity(first).get_ref::<PointLight>().unwrap().last_changed(), changed);

        // Gone with the light; none per vertex.
        app.world_mut().despawn(tube);
        app.update();
        assert!(parts(&mut app).is_empty());
        let tube = app.world_mut().spawn((NosPointLight { length: 2.6, ..default() }, turned, shown)).id();
        app.update();
        assert_eq!(parts(&mut app).len(), 11);
        app.world_mut().resource_mut::<NosEnvironment>().lighting_method = Some(LightingMethod::PerVertex);
        app.update();
        assert!(parts(&mut app).is_empty() && app.world().get::<PointLight>(tube).is_none());
    }

    #[test]
    fn shadow_quality_sets_the_shadow_maps() {
        use ShadowQuality::*;
        assert_eq!(ShadowQuality::default(), Medium);
        assert_eq!((Medium.point_map_size(), Medium.spot_map_size()), (1024, 2048), "Bevy's own sizes");
        assert_eq!(Medium.filtering(), ShadowFilteringMethod::default(), "and its own soft edges");
        assert!(Low.point_map_size() < Medium.point_map_size() && Medium.point_map_size() < High.point_map_size());
        assert_eq!(Low.filtering(), ShadowFilteringMethod::Hardware2x2, "hard edges");
        assert!(!Off.casts() && ShadowQuality::ALL[1..].iter().all(|q| q.casts()));
        let names: Vec<&str> = ShadowQuality::ALL.iter().map(|q| q.name()).collect();
        assert_eq!(names, ["Off", "Low", "Medium", "High"]);
    }

    #[test]
    fn lights_cast_shadows_per_pixel_when_theirs_are_on() {
        let mut app = app(LightingMethod::PerPixel);
        app.insert_resource(PointLightShadowMap::default()).insert_resource(DirectionalLightShadowMap::default());
        let world = app.world_mut();
        let bulb = world.spawn(NosPointLight::default()).id();
        let fill = world.spawn(NosPointLight { shadows: false, ..default() }).id();
        let spot_lamp = world.spawn(NosPointLight { angle: Some(30.0), ..default() }).id();
        let torch = world.spawn(NosSpotLight::default()).id();
        let tube = world.spawn((NosPointLight { length: 2.6, ..default() }, GlobalTransform::IDENTITY, InheritedVisibility::VISIBLE)).id();
        let off = world.spawn((NosPointLight::default(), LightHidden)).id();
        let torch_off = world.spawn((NosSpotLight::default(), LightHidden)).id();
        let camera = world.spawn(Camera3d::default()).id();
        app.update();

        let casts = |app: &mut App| {
            let world = app.world_mut();
            let point = |e: Entity| world.get::<PointLight>(e).unwrap().shadows_enabled;
            let spot = |e: Entity| world.get::<SpotLight>(e).unwrap().shadows_enabled;
            [point(bulb), point(fill), spot(spot_lamp), spot(torch)]
        };
        assert_eq!(casts(&mut app), [true, false, true, true], "on by default, as Unreal's; off where a light says");
        let world = app.world();
        assert!(!world.get::<PointLight>(off).unwrap().shadows_enabled, "switched off: no shadow maps drawn");
        assert!(!world.get::<SpotLight>(torch_off).unwrap().shadows_enabled, "a flashlight switched off neither");
        let world = app.world_mut();
        let parts: Vec<bool> = world.query_filtered::<&PointLight, With<TubeLightPart>>().iter(world).map(|p| p.shadows_enabled).collect();
        assert_eq!(parts.len(), 11);
        assert!(parts.iter().all(|on| !on), "a tube's row casts none");
        assert_eq!(world.resource::<PointLightShadowMap>().size, 1024);
        assert_eq!(world.get::<ShadowFilteringMethod>(camera), Some(&ShadowFilteringMethod::Gaussian));
        let _ = tube;

        // Switched by game code, then the project's quality changes.
        app.world_mut().get_mut::<NosSpotLight>(torch).unwrap().shadows = false;
        app.update();
        assert_eq!(casts(&mut app), [true, false, true, false]);
        app.world_mut().resource_mut::<ProjectSettings>().rendering.shadow_quality = ShadowQuality::High;
        app.update();
        let world = app.world();
        assert_eq!(world.resource::<PointLightShadowMap>().size, 2048);
        assert_eq!(world.resource::<DirectionalLightShadowMap>().size, 4096, "spot lights' maps");
        app.world_mut().resource_mut::<ProjectSettings>().rendering.shadow_quality = ShadowQuality::Low;
        app.update();
        assert_eq!(app.world().get::<ShadowFilteringMethod>(camera), Some(&ShadowFilteringMethod::Hardware2x2));
        app.world_mut().resource_mut::<ProjectSettings>().rendering.shadow_quality = ShadowQuality::Off;
        app.update();
        assert_eq!(casts(&mut app), [false; 4], "none at all");
    }

    #[test]
    fn see_through_surfaces_cast_no_shadows() {
        let mut app = app(LightingMethod::PerPixel);
        let mut materials = Assets::<NosMaterial>::default();
        let solid = materials.add(NosMaterial::default());
        let glass = materials.add(NosMaterial { alpha_mode: AlphaMode::Blend, ..default() });
        app.insert_resource(materials);
        let world = app.world_mut();
        let wall = world.spawn(MeshMaterial3d(solid.clone())).id();
        let window = world.spawn(MeshMaterial3d(glass.clone())).id();
        let kept = world.spawn((MeshMaterial3d(solid.clone()), NotShadowCaster)).id();
        app.update();
        let casts_none = |app: &App, e: Entity| app.world().get::<NotShadowCaster>(e).is_some();
        assert!(!casts_none(&app, wall));
        assert!(casts_none(&app, window), "glass casts none");
        assert!(casts_none(&app, kept), "one told so elsewhere keeps it");

        // Glass made solid (a fade ends) casts again; the other stays as told.
        app.world_mut().resource_mut::<Assets<NosMaterial>>().get_mut(&glass).unwrap().alpha_mode = AlphaMode::Opaque;
        app.update();
        assert!(!casts_none(&app, window));
        assert!(casts_none(&app, kept));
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
