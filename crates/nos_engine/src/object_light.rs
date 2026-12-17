//! Baked light for things that move.
//!
//! Baked lights live in the vertex colours of static geometry, so doors,
//! characters and physics props would miss them. Instead, each such object
//! asks which baked lights reach its middle, using the baker's shadow rays, and
//! gets one colour with one direction: enough to look part of the room.

use std::{collections::HashMap, ops::Range};

use bevy::{
    prelude::*,
    render::{mesh::MeshTag, primitives::Aabb},
    transform::TransformSystem,
};

use crate::{
    bake::{StaticGeometry, StaticOccluders},
    copies::ModelCopy,
    level::LevelObject,
    render::{linear_rgb, time_of_day::EnvironmentNow, Lamp, LightMobility, NosEnvironment, NosMaterial, NosPointLight},
    EngineMode,
};

pub struct ObjectLightPlugin;

impl Plugin for ObjectLightPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            light_moving_objects
                .after(TransformSystem::TransformPropagate)
                .run_if(resource_exists::<StaticOccluders>)
                // Lit per pixel, moving things are lit by the real-time lights.
                .run_if(crate::render::lighting::per_vertex)
                .run_if(crate::render::draw_mode::not_drawing_collision),
        );
    }
}

/// Light fades to its new value at this rate, so walking through a doorway or a
/// shadow's edge doesn't pop.
const FADE_PER_SECOND: f32 = 10.0;

/// How many ways a moving object looks around it for light.
const RAYS: u32 = 24;

/// Baked light arriving at one point.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ObjectLight {
    /// Linear, 1 = fully lit, at most 2.
    pub color: Vec3,
    /// Towards where most of it comes from; its length says how much.
    pub direction: Vec3,
}

impl ObjectLight {
    fn lerp(self, to: Self, s: f32) -> Self {
        Self {
            color: self.color.lerp(to.color, s),
            direction: self.direction.lerp(to.direction, s),
        }
    }

    /// Everything in 32 bits, as that's what Bevy passes per object: colour
    /// 3x5, direction 2x6 (octahedral), share of directional light 5. Never 0,
    /// which means "not set". Unpacked in `nos_vertex_lit.wgsl`.
    pub fn pack(self) -> u32 {
        let channel = |c: f32| ((c / 2.0).clamp(0.0, 1.0).sqrt() * 31.0).round() as u32;
        let share = self.direction.length().min(1.0);
        let d = self.direction.try_normalize().unwrap_or(Vec3::Y);
        let d = d / (d.x.abs() + d.y.abs() + d.z.abs());
        let mut flat = d.truncate();
        if d.z < 0.0 {
            let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
            flat = Vec2::new((1.0 - d.y.abs()) * sign(d.x), (1.0 - d.x.abs()) * sign(d.y));
        }
        let axis = |v: f32| ((v * 0.5 + 0.5) * 62.0).round() as u32 + 1;
        channel(self.color.x)
            | channel(self.color.y) << 5
            | channel(self.color.z) << 10
            | axis(flat.x) << 15
            | axis(flat.y) << 21
            | ((share * 31.0).round() as u32) << 27
    }
}

impl ObjectLight {
    /// [`ObjectLight::pack`] for many things side by side: packed colours are a
    /// tenth apart, so alone each channel would round its own way and a field of
    /// grass be spotted green and brown. Of colours a little brighter or darker,
    /// the one that keeps its hue best is taken.
    pub(crate) fn pack_keeping_hue(self) -> u32 {
        let mut best = (f32::MAX, self);
        for step in -6..=6 {
            let brighter = step as f32 * 0.015;
            let color = self.color * (1.0 + brighter);
            if color.max_element() > 2.0 && step > 0 {
                break;
            }
            let packed = color.to_array().map(|c| ((c / 2.0).sqrt() * 31.0).round().powi(2) / (31.0 * 31.0) * 2.0);
            let off = (Vec3::from(packed) + 1e-3) / (color + 1e-3);
            let error = off.max_element() / off.min_element() - 1.0 + brighter.abs() * 0.2;
            if error < best.0 {
                best = (error, Self { color, ..self });
            }
        }
        best.1.pack()
    }
}

/// Evenly spread directions, for how open the surroundings are.
pub(crate) fn all_around(count: u32) -> impl ExactSizeIterator<Item = Vec3> {
    (0..count).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos(); // golden angle
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * cos, y, r * sin)
    })
}

/// Light arriving at something, on average over `places` in it, with what's
/// around it seen along `rays`; what's its `own` among what stops light
/// ([`StaticOccluders::own`]) isn't in its way.
pub(crate) fn light_at(
    places: &[Vec3],
    rays: impl ExactSizeIterator<Item = Vec3>,
    occluders: &StaticOccluders,
    env: &NosEnvironment,
    lamps: &[Lamp],
    own: Option<&Range<u32>>,
) -> ObjectLight {
    let share = places.len().max(1) as f32;
    // Reflected by surfaces, or the sky's.
    let count = rays.len().max(1) as f32;
    let sky = linear_rgb(env.ambient_color) * env.ambient_intensity;
    let mut ambient = Vec3::ZERO;
    for (direction, &at) in rays.zip(places.iter().cycle()) {
        ambient += occluders.bounced_light(at, direction).map_or(sky, |light| light + sky * 0.3);
    }
    ambient /= count;

    let mut arriving: Vec<(Vec3, Vec3)> = Vec::new(); // colour, direction
    let to_sun = (-env.sun_direction).try_normalize().unwrap_or(Vec3::Y);
    let blocked = |at: Vec3, direction: Vec3, distance: f32| occluders.hit_within_but(at, direction, distance, own);
    for &at in places {
        if env.sun_intensity > 0.0 && !(env.sun_shadows && blocked(at, to_sun, 1.0e4)) {
            arriving.push((linear_rgb(env.sun_color) * env.sun_intensity / share, to_sun));
        }
        for lamp in lamps {
            // A few places along a tube.
            let along: &[f32] = if lamp.axis == Vec3::ZERO { &[0.0] } else { &[-0.8, -0.4, 0.0, 0.4, 0.8] };
            for part in along {
                let offset = lamp.position + lamp.axis * *part - at;
                let light = lamp.reaching(-offset) / along.len() as f32 / share;
                if light == Vec3::ZERO {
                    continue;
                }
                let (direction, distance) = (offset.normalize_or(Vec3::Y), offset.length());
                if !(lamp.shadows && blocked(at, direction, distance - 0.02)) {
                    arriving.push((light, direction));
                }
            }
        }
    }

    let brightness = |c: Vec3| c.dot(Vec3::new(0.3, 0.6, 0.1));
    let direct: Vec3 = arriving.iter().map(|(color, _)| *color).sum();
    let pull: Vec3 = arriving.iter().map(|(color, dir)| *dir * brightness(*color)).sum();
    let total = direct + ambient;
    ObjectLight {
        color: total.min(Vec3::splat(2.0)),
        direction: pull / brightness(total).max(1e-5),
    }
}

#[allow(clippy::type_complexity)]
fn light_moving_objects(
    mut commands: Commands,
    time: Res<Time>,
    mode: Res<State<EngineMode>>,
    occluders: Res<StaticOccluders>,
    env: EnvironmentNow,
    lights: Query<(&NosPointLight, &GlobalTransform), Without<Mesh3d>>,
    mut meshes: Query<
        (Entity, &mut GlobalTransform, Option<&Aabb>, Option<&mut MeshTag>, Option<&ModelCopy>),
        (With<MeshMaterial3d<NosMaterial>>, Without<StaticGeometry>, With<Mesh3d>),
    >,
    stays: Query<(), With<StaticGeometry>>,
    parents: Query<&ChildOf>,
    objects: Query<(), With<LevelObject>>,
    current: Query<&ObjectLight>,
) {
    // `Both` lights reach moving objects as dynamic lights already.
    let lights: Vec<Lamp> = lights
        .iter()
        .filter(|(light, _)| light.mode == LightMobility::Baked)
        .map(|(light, transform)| Lamp::new(light, transform))
        .collect();

    // All parts of one object get the same light, or they'd show seams.
    let mut middles: HashMap<Entity, (Vec3, f32)> = HashMap::new();
    // Copies in something static have a baked light each ([`crate::copies`]).
    let has_own = |copy: Option<&ModelCopy>| copy.is_some_and(|copy| stays.contains(copy.object));
    for (entity, transform, aabb, _, copy) in &meshes {
        if has_own(copy) {
            continue;
        }
        let root = parents.root_ancestor(entity);
        if objects.contains(root) {
            let middle = aabb.map_or(Vec3::ZERO, |a| a.center.into());
            let sum = middles.entry(root).or_default();
            *sum = (sum.0 + transform.transform_point(middle), sum.1 + 1.0);
        }
    }
    let mut tags = HashMap::new();
    for (root, (sum, count)) in middles {
        let target = light_at(&[sum / count], all_around(RAYS), &occluders, &env, &lights, None);
        let light = match current.get(root) {
            Ok(now) if *mode.get() == EngineMode::Playing => {
                now.lerp(target, (FADE_PER_SECOND * time.delta_secs()).min(1.0))
            }
            _ => target,
        };
        if current.get(root) != Ok(&light) {
            commands.entity(root).try_insert(light);
        }
        tags.insert(root, light.pack());
    }

    for (entity, mut transform, _, tag, copy) in &mut meshes {
        if has_own(copy) {
            continue;
        }
        let Some(&new) = tags.get(&parents.root_ancestor(entity)) else {
            continue;
        };
        match tag {
            Some(tag) if tag.0 == new => continue,
            Some(mut tag) => tag.0 = new,
            None => {
                commands.entity(entity).try_insert(MeshTag(new));
            }
        }
        // Bevy 0.16 doesn't upload a new tag unless something else changed too.
        transform.set_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::Affine3A;

    #[test]
    fn walls_keep_light_out_and_direction_points_at_the_lamp() {
        let wall = Mesh::from(Cuboid::new(0.2, 4.0, 8.0));
        let occluders =
            StaticOccluders::new([(&wall, Affine3A::from_translation(Vec3::X * 2.0))].into_iter());
        let env = NosEnvironment { sun_intensity: 0.0, ambient_intensity: 0.0, ..default() };
        let red = NosPointLight { color: Color::srgb(1.0, 0.0, 0.0), intensity: 1.0, ..default() };
        let red = [Lamp::new(&red, &GlobalTransform::IDENTITY)];
        let near = light_at(&[Vec3::X], all_around(RAYS), &occluders, &env, &red, None);
        assert!(near.color.x > 0.5 && near.color.y == 0.0, "{near:?}");
        assert!(near.direction.distance(Vec3::NEG_X) < 0.01, "{near:?}");
        let behind = light_at(&[Vec3::X * 3.0], all_around(RAYS), &occluders, &env, &red, None);
        assert_eq!(behind.color, Vec3::ZERO);
        assert_ne!(behind.pack(), 0, "0 means no light was worked out");
    }

    #[test]
    fn the_sun_is_kept_out_by_a_roof_unless_it_casts_no_shadows() {
        let roof = Mesh::from(Cuboid::new(8.0, 0.2, 8.0));
        let occluders = StaticOccluders::new([(&roof, Affine3A::from_translation(Vec3::Y * 3.0))].into_iter());
        let env = NosEnvironment { sun_direction: Vec3::NEG_Y, ambient_intensity: 0.0, ..default() };
        assert_eq!(light_at(&[Vec3::Y], all_around(RAYS), &occluders, &env, &[], None).color, Vec3::ZERO);
        let through = NosEnvironment { sun_shadows: false, ..env };
        assert!(light_at(&[Vec3::Y], all_around(RAYS), &occluders, &through, &[], None).color.x > 0.5);
    }
}
