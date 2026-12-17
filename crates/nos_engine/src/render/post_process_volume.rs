//! Post Process Volumes: boxes placed in the level whose screen effects (their
//! Post Process Materials) and picture settings (bloom, tone mapping, blended
//! in [`super::picture`]) work on a view while it's inside, faded in over a
//! blend distance around the box (Unreal's `APostProcessVolume`).
//!
//! What a camera draws each frame ([`FinalScreenEffects`]) is the effects of
//! every volume it's in, lowest priority first, each mixed in by how far
//! inside it is and its blend weight, then the camera's own effects
//! (`ScreenEffects`: its Post Process Materials, or those game code put on),
//! as Unreal blends volumes first and the camera's settings last. A camera
//! effect whose shader no volume has is drawn after the volumes' effects; one
//! whose shader a volume has takes that effect's place in the order (with
//! volumes giving Grey then Dark and the camera Grey, the camera's Grey is
//! drawn, under Dark). The same shader from two volumes isn't drawn twice
//! either: the later one blends its weight and settings into the earlier one.
//!
//! Unlike Unreal, a volume's partial amount scales its effect's weight (how
//! much of the effect's picture is mixed over the picture before it);
//! Unreal draws a partly-weighted material at full strength with its
//! parameters lerped from their defaults (`OverrideBlendableSettings`).
//!
//! The player's view, the editor's viewport and Cameras placed in the level
//! (their lenses) all see the volumes they're in.

use bevy::{prelude::*, transform::TransformSystem};
use serde::{Deserialize, Serialize};

use super::picture::PictureSettings;
use super::screen_effect::{check_effect_shaders, EffectShaders, ScreenEffect, ScreenEffects};
use crate::level::{ListOrder, LevelObject, ObjectKind};

pub struct PostProcessVolumePlugin;

impl Plugin for PostProcessVolumePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            update_final_effects.after(TransformSystem::TransformPropagate).after(check_effect_shaders),
        );
    }
}

/// Settings of a Post Process Volume placed in the level: a box (turned and
/// sized with the object) and the screen effects that work while the view is
/// in it. Unreal: `APostProcessVolume` (its brush, Priority, Blend Radius,
/// Blend Weight, Enabled, Infinite Extent (Unbound) and
/// `Settings.WeightedBlendables`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PostProcessVolume {
    /// The box, metres across along X, Y and Z, before the object's scale.
    /// Unreal: the volume's brush (200 units, 2 m, by default).
    pub size: [f32; 3],
    /// Where volumes overlap, a higher one is applied later, over the others.
    /// Unreal: `Priority`.
    pub priority: f32,
    /// Metres outside the box over which its effects fade in. Unreal:
    /// `BlendRadius` (100 units, 1 m, by default).
    pub blend_radius: f32,
    /// 0 to 1: how much of its effects it gives, inside the box. Unreal:
    /// `BlendWeight`.
    pub blend_weight: f32,
    /// Off: it does nothing. Unreal: `bEnabled`.
    pub enabled: bool,
    /// Works everywhere, wherever the view is (its box and blend distance
    /// don't count). Unreal: `bUnbound`, "Infinite Extent (Unbound)".
    pub unbound: bool,
    /// Its Post Process Materials: screen effects run over the picture of a
    /// view inside it, in this order, each with its weight and settings.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<ScreenEffect>,
    /// What it sets of the picture's exposure, tone mapping, bloom, ambient
    /// occlusion and volumetric fog (lit per pixel). Unreal: the volume's `Settings`.
    #[serde(skip_serializing_if = "PictureSettings::is_empty")]
    pub picture: PictureSettings,
}

impl Default for PostProcessVolume {
    /// Unreal's: enabled, priority 0, a 1 m blend distance, full weight; a
    /// 2 m box.
    fn default() -> Self {
        Self {
            size: [2.0; 3],
            priority: 0.0,
            blend_radius: 1.0,
            blend_weight: 1.0,
            enabled: true,
            unbound: false,
            effects: Vec::new(),
            picture: PictureSettings::default(),
        }
    }
}

impl PostProcessVolume {
    /// How much of its effects a view at `at` gets, 0 to 1, with the volume
    /// placed at `place`: its blend weight inside the box, less and less
    /// through its blend distance outside it, 0 further away or when it's off.
    /// Unreal: `IInterface_PostProcessVolume::EncompassesPoint` with the
    /// volume's blend radius, then its weight.
    pub fn weight_at(&self, place: &GlobalTransform, at: Vec3) -> f32 {
        let weight = if self.blend_weight.is_nan() { 0.0 } else { self.blend_weight.clamp(0.0, 1.0) };
        if !self.enabled || weight == 0.0 {
            return 0.0;
        }
        if self.unbound {
            return weight;
        }
        let (scale, rotation, middle) = place.to_scale_rotation_translation();
        let half = Vec3::from(self.size).abs() * scale.abs() / 2.0;
        let local = rotation.inverse() * (at - middle);
        let outside = (local.abs() - half).max(Vec3::ZERO).length();
        if outside <= 0.0 {
            return weight;
        }
        let blend = self.blend_radius.max(0.0);
        if outside >= blend {
            return 0.0;
        }
        weight * (1.0 - outside / blend)
    }
}

/// On a camera: the screen effects it draws this frame, worked out from its
/// own (`ScreenEffects`) and the Post Process Volumes it's in. What the
/// picture shows; change the camera's own effects (or a volume's) instead of
/// this. Unreal: a view's `FFinalPostProcessSettings`.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct FinalScreenEffects(pub Vec<ScreenEffect>);

/// On a camera whose picture Post Process Volumes don't change: only its own
/// effects are drawn. For previews of something outside the level, such as
/// the editor's thumbnails (Unreal draws those in a scene of their own).
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct IgnorePostProcessVolumes;

/// What a view draws: the effects of `volumes` (each with how much the view
/// is in it, 0 to 1), lowest priority first, then the camera's `own` over
/// them. `default` gives a shader's setting where an effect doesn't set it
/// (the shader's own default: one number in the first place, or a vector),
/// for blending the same shader from two places.
pub fn final_effects<'a>(
    volumes: impl IntoIterator<Item = (&'a PostProcessVolume, f32)>,
    own: &[ScreenEffect],
    default: impl Fn(&str, &str) -> Option<[f32; 4]>,
) -> Vec<ScreenEffect> {
    let mut volumes: Vec<(&PostProcessVolume, f32)> = volumes.into_iter().filter(|(_, weight)| *weight > 0.0).collect();
    // Stable: volumes of the same priority keep the order they're given in.
    volumes.sort_by(|a, b| a.0.priority.total_cmp(&b.0.priority));
    let mut result: Vec<ScreenEffect> = Vec::new();
    for (volume, amount) in volumes {
        for effect in volume.effects.iter().filter(|e| !e.shader.trim().is_empty()) {
            match result.iter_mut().find(|e| e.shader == effect.shader) {
                Some(before) => blend(before, effect, amount, &default),
                None => result.push(ScreenEffect { weight: effect.weight * amount, ..effect.clone() }),
            }
        }
    }
    let from_volumes = result.len();
    for effect in own {
        match result[..from_volumes].iter_mut().find(|e| !effect.shader.is_empty() && e.shader == effect.shader) {
            // The camera's own count fully, as Unreal's camera settings at weight 1.
            Some(before) => *before = effect.clone(),
            None => result.push(effect.clone()),
        }
    }
    result
}

/// `before` moved `amount` (0 to 1) of the way to `after`: its weight and
/// each setting either of them sets, vectors and colours number by number.
/// Unreal blends a post-process material's parameters into one already there
/// the same way.
fn blend(before: &mut ScreenEffect, after: &ScreenEffect, amount: f32, default: &impl Fn(&str, &str) -> Option<[f32; 4]>) {
    before.weight += (after.weight - before.weight) * amount;
    let mut names: Vec<String> = before.values.iter().map(|(n, _)| n.clone()).collect();
    names.extend(after.values.iter().map(|(n, _)| n.clone()).filter(|n| before.value(n).is_none()));
    for name in names {
        let shader_default = default(&before.shader, &name).map(|d| d[0]);
        let (Some(from), Some(to)) = (
            before.value(&name).or(shader_default).or(after.value(&name)),
            after.value(&name).or(shader_default).or(before.value(&name)),
        ) else {
            continue;
        };
        before.set_value(&name, from + (to - from) * amount);
    }
    let mut names: Vec<String> = before.vectors.iter().map(|(n, _)| n.clone()).collect();
    names.extend(after.vectors.iter().map(|(n, _)| n.clone()).filter(|n| before.vector(n).is_none()));
    for name in names {
        let shader_default = default(&before.shader, &name);
        let (Some(from), Some(to)) = (
            before.vector(&name).or(shader_default).or(after.vector(&name)),
            after.vector(&name).or(shader_default).or(before.vector(&name)),
        ) else {
            continue;
        };
        before.set_vector(&name, std::array::from_fn(|i| from[i] + (to[i] - from[i]) * amount));
    }
}

/// The level's volumes with their places, always in the same order for volumes
/// of the same priority: the Outliner's.
pub(super) fn volumes_in_order<'a>(
    objects: &'a Query<(&LevelObject, &GlobalTransform, Option<&ListOrder>)>,
) -> Vec<(&'a PostProcessVolume, &'a GlobalTransform)> {
    let mut volumes: Vec<(&PostProcessVolume, &GlobalTransform, u64)> = objects
        .iter()
        .filter_map(|(object, place, order)| match &object.0 {
            ObjectKind::PostProcessVolume(volume) => Some((volume, place, order.map_or(0, |o| o.0))),
            _ => None,
        })
        .collect();
    volumes.sort_by_key(|(_, _, order)| *order);
    volumes.into_iter().map(|(volume, place, _)| (volume, place)).collect()
}

/// Each 3D camera's [`FinalScreenEffects`], from where it is now.
fn update_final_effects(
    mut commands: Commands,
    cameras: Query<
        (Entity, &Camera, &GlobalTransform, Option<&ScreenEffects>, Option<&FinalScreenEffects>, Has<IgnorePostProcessVolumes>),
        With<Camera3d>,
    >,
    objects: Query<(&LevelObject, &GlobalTransform, Option<&ListOrder>)>,
    shaders: Res<EffectShaders>,
) {
    let volumes = volumes_in_order(&objects);
    let default = |shader: &str, name: &str| shaders.settings(shader)?.get(name).map(|s| s.default);
    for (entity, camera, place, own, before, ignore) in &cameras {
        if !camera.is_active {
            continue;
        }
        let at = place.translation();
        let inside = volumes.iter().filter(|_| !ignore).map(|(volume, place)| (*volume, volume.weight_at(place, at)));
        let own = own.map_or(&[][..], |e| &e.0[..]);
        let effects = final_effects(inside, own, default);
        match before {
            Some(before) if before.0 == effects => {}
            None if effects.is_empty() => {}
            Some(_) if effects.is_empty() => drop(commands.entity(entity).remove::<FinalScreenEffects>()),
            _ => drop(commands.entity(entity).insert(FinalScreenEffects(effects))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{spawn_object, LevelObjectData};

    fn effect(shader: &str, weight: f32, values: &[(&str, f32)]) -> ScreenEffect {
        ScreenEffect { shader: shader.into(), weight, values: values.iter().map(|(n, v)| (n.to_string(), *v)).collect(), ..default() }
    }

    fn shown(effects: &[ScreenEffect]) -> Vec<(&str, f32)> {
        effects.iter().map(|e| (e.shader.as_str(), e.weight)).collect()
    }

    #[test]
    fn a_volume_works_inside_its_box_and_fades_out_over_its_blend_distance() {
        let volume = PostProcessVolume { size: [4.0, 2.0, 4.0], blend_radius: 2.0, ..default() };
        let place = GlobalTransform::from_xyz(10.0, 0.0, 0.0);
        assert_eq!(volume.weight_at(&place, Vec3::new(10.0, 0.0, 0.0)), 1.0, "in the middle");
        assert_eq!(volume.weight_at(&place, Vec3::new(11.9, 0.9, -1.9)), 1.0, "by a corner, inside");
        assert!((volume.weight_at(&place, Vec3::new(13.0, 0.0, 0.0)) - 0.5).abs() < 1e-5, "half way through the blend distance");
        assert_eq!(volume.weight_at(&place, Vec3::new(14.5, 0.0, 0.0)), 0.0, "further away");
        assert_eq!(volume.weight_at(&place, Vec3::ZERO), 0.0);

        let half = PostProcessVolume { blend_weight: 0.5, ..volume.clone() };
        assert_eq!(half.weight_at(&place, Vec3::new(10.0, 0.0, 0.0)), 0.5, "its blend weight");
        let off = PostProcessVolume { enabled: false, ..volume.clone() };
        assert_eq!(off.weight_at(&place, Vec3::new(10.0, 0.0, 0.0)), 0.0, "not enabled");
        let everywhere = PostProcessVolume { unbound: true, blend_weight: 0.8, ..volume.clone() };
        assert_eq!(everywhere.weight_at(&place, Vec3::new(-500.0, 30.0, 0.0)), 0.8, "unbound");
        let sharp = PostProcessVolume { blend_radius: 0.0, ..volume.clone() };
        assert_eq!(sharp.weight_at(&place, Vec3::new(12.01, 0.0, 0.0)), 0.0, "no blend distance: only inside");

        // Turned a quarter round and twice as long along its own X: 8 m along Z.
        let turned = GlobalTransform::from(
            Transform::from_xyz(10.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(90f32.to_radians())).with_scale(Vec3::new(2.0, 1.0, 1.0)),
        );
        assert_eq!(volume.weight_at(&turned, Vec3::new(10.0, 0.0, 3.9)), 1.0, "turned and scaled with the object");
        assert!((volume.weight_at(&turned, Vec3::new(13.0, 0.0, 0.0)) - 0.5).abs() < 1e-5, "its X is the world's Z");
    }

    #[test]
    fn volumes_blend_by_priority_and_the_cameras_own_effects_count_last() {
        let no_default = |_: &str, _: &str| None;
        let own = [effect("Tape.wgsl", 1.0, &[])];
        assert_eq!(final_effects([], &own, no_default), own, "no volumes: the camera's own");

        let grey = PostProcessVolume { effects: vec![effect("Grey.wgsl", 1.0, &[("amount", 1.0)])], ..default() };
        let dark = PostProcessVolume { priority: 2.0, effects: vec![effect("Dark.wgsl", 0.6, &[])], ..default() };
        let drawn = final_effects([(&dark, 1.0), (&grey, 0.5), (&grey, 0.0)], &own, no_default);
        assert_eq!(shown(&drawn), [("Grey.wgsl", 0.5), ("Dark.wgsl", 0.6), ("Tape.wgsl", 1.0)], "lowest priority first, camera last");
        assert_eq!(drawn[0].values, [("amount".to_owned(), 1.0)], "a new one keeps its settings, its weight faded");

        // The same shader: a higher priority one blends its weight and settings
        // into the one before.
        let greyer = PostProcessVolume { priority: 1.0, effects: vec![effect("Grey.wgsl", 0.0, &[("amount", 0.5), ("tint", 1.0)])], ..default() };
        let shader_default = |shader: &str, name: &str| match (shader, name) {
            ("Grey.wgsl", "tint") => Some([0.0; 4]),
            ("Grey.wgsl", "edge") => Some([1.0, 1.0, 1.0, 0.0]),
            _ => None,
        };
        let drawn = final_effects([(&greyer, 0.5), (&grey, 1.0)], &[], shader_default);
        assert_eq!(shown(&drawn), [("Grey.wgsl", 0.5)], "drawn once, half way to its weight");
        assert_eq!(drawn[0].value("amount"), Some(0.75));
        assert_eq!(drawn[0].value("tint"), Some(0.5), "from the shader's default");

        // Vectors and colours, number by number.
        let mut red = effect("Grey.wgsl", 1.0, &[]);
        red.set_vector("edge", [1.0, 0.0, 0.0, 0.0]);
        red.set_vector("centre", [0.5, 0.5, 0.0, 0.0]);
        let mut moved = effect("Grey.wgsl", 1.0, &[]);
        moved.set_vector("centre", [0.7, 0.3, 0.0, 0.0]);
        let reds = PostProcessVolume { effects: vec![red], ..default() };
        let moves = PostProcessVolume { priority: 1.0, effects: vec![moved], ..default() };
        let drawn = final_effects([(&reds, 1.0), (&moves, 0.5)], &[], shader_default);
        assert_eq!(drawn[0].vector("edge"), Some([1.0, 0.5, 0.5, 0.0]), "half way to the shader's white");
        let centre = drawn[0].vector("centre").unwrap();
        assert!((centre[0] - 0.6).abs() < 1e-6 && (centre[1] - 0.4).abs() < 1e-6, "{centre:?}");

        // The camera's own effect of the same shader is the one drawn.
        let own = [effect("Grey.wgsl", 0.3, &[]), effect("", 1.0, &[])];
        let drawn = final_effects([(&grey, 1.0)], &own, no_default);
        assert_eq!(shown(&drawn), [("Grey.wgsl", 0.3), ("", 1.0)]);
        assert!(drawn[0].values.is_empty());
        let empty = PostProcessVolume { effects: vec![effect(" ", 1.0, &[])], ..default() };
        assert!(final_effects([(&empty, 1.0)], &[], no_default).is_empty(), "an element without a shader adds nothing");
    }

    #[test]
    fn a_camera_draws_the_volumes_it_is_in() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .init_resource::<EffectShaders>()
            .add_systems(PostUpdate, update_final_effects.after(TransformSystem::TransformPropagate));
        let grey = PostProcessVolume { size: [4.0; 3], effects: vec![effect("Grey.wgsl", 1.0, &[])], ..default() };
        let place = Transform::from_xyz(0.0, 0.0, -20.0);
        let data = LevelObjectData::new("Post Process Volume", place, ObjectKind::PostProcessVolume(grey.clone()));
        spawn_object(app.world_mut(), &data);
        let view = app.world_mut().spawn((Camera3d::default(), ScreenEffects(vec![effect("Tape.wgsl", 1.0, &[])]))).id();
        let preview = app.world_mut().spawn((Camera3d::default(), IgnorePostProcessVolumes, Transform::from_xyz(0.0, 0.0, -20.0))).id();
        let drawn = |app: &App, camera: Entity| app.world().get::<FinalScreenEffects>(camera).map(|e| shown(&e.0).iter().map(|(s, w)| (s.to_string(), *w)).collect::<Vec<_>>());

        app.update();
        assert_eq!(drawn(&app, view).unwrap(), [("Tape.wgsl".to_owned(), 1.0)], "outside: only its own");
        assert_eq!(drawn(&app, preview), None, "a preview has none");

        app.world_mut().get_mut::<Transform>(view).unwrap().translation = Vec3::new(0.0, 1.0, -21.0);
        app.update();
        assert_eq!(drawn(&app, view).unwrap(), [("Grey.wgsl".to_owned(), 1.0), ("Tape.wgsl".to_owned(), 1.0)], "inside");

        // Edited in Details: turned off.
        let mut off = data.clone();
        off.kind = ObjectKind::PostProcessVolume(PostProcessVolume { enabled: false, ..grey });
        let volume = app.world_mut().query_filtered::<Entity, With<LevelObject>>().single(app.world()).unwrap();
        assert!(crate::level::apply_object(app.world_mut(), volume, &off), "changed without being built again");
        app.update();
        assert_eq!(drawn(&app, view).unwrap(), [("Tape.wgsl".to_owned(), 1.0)]);
        app.world_mut().entity_mut(view).remove::<ScreenEffects>();
        app.update();
        assert_eq!(drawn(&app, view), None, "nothing to draw");
    }

    #[test]
    fn a_volume_is_saved_with_what_differs() {
        let plain = ron::to_string(&PostProcessVolume::default()).unwrap();
        assert!(!plain.contains("effects") && !plain.contains("picture"), "{plain}");
        let saved = ron::to_string(&ObjectKind::PostProcessVolume(PostProcessVolume {
            priority: 1.0,
            effects: vec![effect("Shaders/Grey.wgsl", 1.0, &[])],
            ..default()
        }))
        .unwrap();
        assert!(saved.starts_with("PostProcessVolume("), "{saved}");
        assert!(saved.contains(r#"effects:[(shader:"Shaders/Grey.wgsl",weight:1.0)]"#), "{saved}");
        let short: PostProcessVolume = ron::from_str("(unbound: true)").unwrap();
        assert_eq!(short, PostProcessVolume { unbound: true, ..default() }, "what isn't written is the default");
    }
}
