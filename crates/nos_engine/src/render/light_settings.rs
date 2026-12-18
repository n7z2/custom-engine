//! What a light can be told that Bevy's lights can't: its **Fade curve** (how it
//! dies off towards its Reach), its **Shine** (its shiny spots) and its
//! **Bounce** (how much of its light comes back from what it lights). Unreal:
//! Light Falloff Exponent, Specular Scale and Indirect Lighting Intensity.
//!
//! Lit per vertex, [`Lamp`](super::Lamp) has the curve and the bake the bounce.
//! Lit per pixel, the lights are Bevy's and have no place for any of these, but
//! what they're sent to the graphics card as (`GpuClusterableObject`) has two
//! numbers left over, always 0: [`write_light_looks`] writes these settings
//! there, after Bevy has sent its lights, for the lights that have any set. So 0
//! means "as every light". Read by `light_looks` and `bounced_from` in
//! `nos_vertex_lit.wgsl` and by `volumetric_fog.wgsl`.
//!
//! This leans on Bevy 0.16's insides: how those numbers lie in memory, and that
//! nothing else uses them. Recheck when Bevy is upgraded (a test draws each).

use std::collections::HashMap;

use bevy::{
    pbr::{GlobalClusterableObjectMeta, GpuClusterableObject, GpuClusterableObjects},
    prelude::*,
    render::{
        render_resource::ShaderType, renderer::RenderQueue, sync_world::RenderEntity, Extract, ExtractSchedule, Render, RenderApp,
        RenderSet,
    },
};

use super::{lighting::TubeLightPart, NosPointLight, NosSpotLight};

/// The Fade curve every light has until set: (1 - distance / Reach)².
pub const FADE_CURVE: f32 = 2.0;
/// The lowest Fade curve: bright nearly up to its Reach.
pub const LEAST_FADE_CURVE: f32 = 0.5;
/// The highest Fade curve: gone soon after it leaves the light.
pub const MOST_FADE_CURVE: f32 = 16.0;
/// The most a light's Shine can be: twice a real light's.
pub const MOST_SHINE: f32 = 2.0;
/// The most a light's Bounce can be.
pub const MOST_BOUNCE: f32 = 6.0;

/// A setting kept between `least` and `most`; something that isn't a number is
/// `usual`.
fn kept_in(value: f32, least: f32, most: f32, usual: f32) -> f32 {
    if value.is_nan() {
        usual
    } else {
        value.clamp(least, most)
    }
}

pub(crate) fn clamp_fade_curve(curve: f32) -> f32 {
    kept_in(curve, LEAST_FADE_CURVE, MOST_FADE_CURVE, FADE_CURVE)
}

pub(crate) fn clamp_shine(share: f32) -> f32 {
    kept_in(share, 0.0, MOST_SHINE, 1.0)
}

pub(crate) fn clamp_bounce(share: f32) -> f32 {
    kept_in(share, 0.0, MOST_BOUNCE, 1.0)
}

/// `light` with `left` of the way to its Reach to go (1 at the light, 0 at its
/// Reach), faded along its Fade `curve`. As `faded` in `nos_vertex_lit.wgsl`.
pub(crate) fn faded(light: Vec3, left: f32, curve: f32) -> Vec3 {
    if curve == FADE_CURVE {
        light * left * left // to the last bit as before there were curves
    } else {
        light * left.powf(curve)
    }
}

/// How a light's settings differ from every light's, as the per-pixel shaders
/// are given them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LightLooks {
    /// The Fade curve less [`FADE_CURVE`], 0 for a light that doesn't fade evenly.
    curve: f32,
    /// Shine less 1.
    shine: f32,
    /// Bounce less 1, only for point lights: a spot's isn't shown per pixel.
    bounce: f32,
}

impl LightLooks {
    fn new(fades_evenly: bool, curve: f32, shine: f32, bounce: f32) -> Self {
        let curve = if fades_evenly { clamp_fade_curve(curve) - FADE_CURVE } else { 0.0 };
        Self { curve, shine: clamp_shine(shine) - 1.0, bounce: clamp_bounce(bounce) - 1.0 }
    }

    fn of_point(light: &NosPointLight) -> Self {
        Self::new(light.fades_evenly, light.fade_curve, light.shine, light.bounce)
    }

    fn of_spot(light: &NosSpotLight) -> Self {
        Self::new(light.fades_evenly, light.fade_curve, light.shine, 1.0)
    }

    /// In Bevy's two numbers left over: the curve (as a share of its most, in the
    /// lower half) and the shine in the first (as WGSL's `pack2x16snorm`), the
    /// bounce in the second. All 0 for every light's.
    fn packed(self) -> [u8; 8] {
        let half = |share: f32| ((share.clamp(-1.0, 1.0) * 32767.0).round() as i16) as u16 as u32;
        let first = half(self.curve / (MOST_FADE_CURVE - FADE_CURVE)) | half(self.shine) << 16;
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&first.to_le_bytes());
        bytes[4..].copy_from_slice(&self.bounce.to_le_bytes());
        bytes
    }
}

/// Every light whose settings aren't every light's, in the render world.
#[derive(Resource, Default)]
struct ChangedLooks(HashMap<Entity, LightLooks>);

pub(super) struct LightSettingsPlugin;

impl Plugin for LightSettingsPlugin {
    fn build(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<ChangedLooks>()
            .add_systems(ExtractSchedule, extract_light_looks)
            // After Bevy has sent its lights (`prepare_lights`, in ManageViews).
            .add_systems(Render, write_light_looks.in_set(RenderSet::PrepareResources));
    }
}

/// Which of Bevy's lights have settings of their own: a light's, or for a part
/// of a tube light its tube's.
#[allow(clippy::type_complexity)]
fn extract_light_looks(
    mut looks: ResMut<ChangedLooks>,
    lights: Extract<
        Query<
            (RenderEntity, Option<&NosPointLight>, Option<&NosSpotLight>, Option<&TubeLightPart>),
            Or<(With<PointLight>, With<SpotLight>)>,
        >,
    >,
    tubes: Extract<Query<&NosPointLight>>,
) {
    looks.0.clear();
    for (entity, point, spot, part) in &lights {
        let tube = part.and_then(|part| tubes.get(part.light).ok());
        let look = point.or(tube).map(LightLooks::of_point).or(spot.map(LightLooks::of_spot)).unwrap_or_default();
        if look != default() {
            looks.0.insert(entity, look);
        }
    }
}

/// Where in what Bevy sends for each light the two numbers left over are: its
/// last eight bytes (`texture_index`, unused for lights, and `pad`).
fn left_over(index: usize) -> u64 {
    let size = GpuClusterableObject::min_size().get();
    (index as u64 + 1) * size - 8
}

fn write_light_looks(looks: Res<ChangedLooks>, lights: Res<GlobalClusterableObjectMeta>, queue: Res<RenderQueue>) {
    if looks.0.is_empty() {
        return;
    }
    let buffer = match &lights.gpu_clusterable_objects {
        GpuClusterableObjects::Storage(buffer) => buffer.buffer(),
        GpuClusterableObjects::Uniform(buffer) => buffer.buffer(),
    };
    let Some(buffer) = buffer else { return };
    for (entity, look) in &looks.0 {
        let Some(place) = lights.entity_to_index.get(entity).map(|index| left_over(*index)) else { continue };
        if place + 8 <= buffer.size() {
            queue.write_buffer(buffer, place, &look.packed());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept_in_range() {
        assert_eq!([0.0, 1.0, 2.0, 99.0, f32::NAN].map(clamp_fade_curve), [LEAST_FADE_CURVE, 1.0, 2.0, MOST_FADE_CURVE, FADE_CURVE]);
        assert_eq!([-1.0, 0.0, 0.4, f32::INFINITY, f32::NAN].map(clamp_shine), [0.0, 0.0, 0.4, MOST_SHINE, 1.0]);
        assert_eq!([-1.0, 0.0, 3.0, f32::INFINITY, f32::NAN].map(clamp_bounce), [0.0, 0.0, 3.0, MOST_BOUNCE, 1.0]);
    }

    #[test]
    fn a_higher_curve_is_gone_sooner_and_all_end_at_the_reach() {
        let at = |left: f32, curve: f32| faded(Vec3::ONE, left, curve).x;
        for curve in [LEAST_FADE_CURVE, 1.0, FADE_CURVE, 8.0, MOST_FADE_CURVE] {
            assert_eq!((at(1.0, curve), at(0.0, curve)), (1.0, 0.0), "{curve}");
        }
        assert!(at(0.5, 1.0) > at(0.5, FADE_CURVE) && at(0.5, FADE_CURVE) > at(0.5, 8.0));
        assert_eq!(at(0.3, FADE_CURVE), 1.0 * 0.3 * 0.3);
        assert!((at(0.3, 2.000_01) - at(0.3, FADE_CURVE)).abs() < 1e-5, "no step beside the usual curve");
    }

    /// 0 is what Bevy has there, so nothing's written for every other light.
    #[test]
    fn a_light_as_every_light_is_packed_as_nothing() {
        assert_eq!(LightLooks::of_point(&default()), default());
        assert_eq!(LightLooks::of_spot(&default()), default());
        assert_eq!(LightLooks::default().packed(), [0; 8]);
        // A curve does nothing to a light that fades as a real lamp's.
        let curved = NosPointLight { fade_curve: 8.0, ..default() };
        assert_eq!(LightLooks::of_point(&curved), default());
        let even = LightLooks::of_point(&NosPointLight { fades_evenly: true, shine: 0.0, bounce: 0.0, ..curved });
        assert_eq!(even, LightLooks { curve: 6.0, shine: -1.0, bounce: -1.0 });

        let halves = |look: LightLooks| {
            let bytes = look.packed();
            let half = |at: usize| i16::from_le_bytes([bytes[at], bytes[at + 1]]) as f32 / 32767.0;
            (half(0) * (MOST_FADE_CURVE - FADE_CURVE), half(2), f32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]))
        };
        let (curve, shine, bounce) = halves(even);
        assert!((curve - 6.0).abs() < 1e-3 && shine == -1.0 && bounce == -1.0, "{curve}, {shine}, {bounce}");
        let low = LightLooks::new(true, LEAST_FADE_CURVE, MOST_SHINE, MOST_BOUNCE);
        assert!((halves(low).0 + 1.5).abs() < 1e-3 && halves(low).1 == 1.0 && halves(low).2 == 5.0);
    }

    /// The numbers the shaders unpack with, and where they're written.
    #[test]
    fn the_shaders_read_what_is_written() {
        assert_eq!(GpuClusterableObject::min_size().get(), 80, "Bevy's light changed: is there still room in it?");
        assert_eq!((left_over(0), left_over(2)), (72, 232));
        let unpacked = format!("unpack2x16snorm((*light).texture_index).x * {:.1}", MOST_FADE_CURVE - FADE_CURVE);
        for shader in [include_str!("nos_vertex_lit.wgsl"), include_str!("volumetric_fog.wgsl")] {
            assert!(shader.contains(&unpacked), "{unpacked}");
        }
    }
}
