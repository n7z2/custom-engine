//! Baked light for things that move.
//!
//! Baked lights live in the vertex colours of static geometry, so doors,
//! characters and physics props would miss them. Instead, each such object
//! asks which baked lights reach its middle, using the baker's shadow rays, and
//! gets one colour with one direction: enough to look part of the room.

use std::collections::HashMap;

use bevy::{
    prelude::*,
    render::{mesh::MeshTag, primitives::Aabb},
    transform::TransformSystem,
};

use crate::{
    bake::{StaticGeometry, StaticOccluders},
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

/// Evenly spread directions, for how open the surroundings are.
fn all_around(count: u32) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos(); // golden angle
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * cos, y, r * sin)
    })
}

fn sample(
    at: Vec3,
    occluders: &StaticOccluders,
    env: &NosEnvironment,
    lamps: &[Lamp],
) -> ObjectLight {
    // From all around: reflected by surfaces, or the sky's.
    const RAYS: u32 = 24;
    let sky = linear_rgb(env.ambient_color) * env.ambient_intensity;
    let mut ambient = Vec3::ZERO;
    for direction in all_around(RAYS) {
        ambient += occluders.bounced_light(at, direction).map_or(sky, |light| light + sky * 0.3);
    }
    ambient /= RAYS as f32;

    let mut arriving: Vec<(Vec3, Vec3)> = Vec::new(); // colour, direction
    let to_sun = (-env.sun_direction).try_normalize().unwrap_or(Vec3::Y);
    if env.sun_intensity > 0.0 && !(env.sun_shadows && occluders.hit_within(at, to_sun, 1.0e4)) {
        arriving.push((linear_rgb(env.sun_color) * env.sun_intensity, to_sun));
    }
    for lamp in lamps {
        // A few places along a tube.
        let places: &[f32] = if lamp.axis == Vec3::ZERO { &[0.0] } else { &[-0.8, -0.4, 0.0, 0.4, 0.8] };
        for place in places {
            let offset = lamp.position + lamp.axis * *place - at;
            let light = lamp.reaching(-offset) / places.len() as f32;
            if light == Vec3::ZERO {
                continue;
            }
            let (direction, distance) = (offset.normalize_or(Vec3::Y), offset.length());
            if !(lamp.shadows && occluders.hit_within(at, direction, distance - 0.02)) {
                arriving.push((light, direction));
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
        (Entity, &mut GlobalTransform, Option<&Aabb>, Option<&mut MeshTag>),
        (With<MeshMaterial3d<NosMaterial>>, Without<StaticGeometry>, With<Mesh3d>),
    >,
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
    for (entity, transform, aabb, _) in &meshes {
        let root = parents.root_ancestor(entity);
        if objects.contains(root) {
            let middle = aabb.map_or(Vec3::ZERO, |a| a.center.into());
            let sum = middles.entry(root).or_default();
            *sum = (sum.0 + transform.transform_point(middle), sum.1 + 1.0);
        }
    }
    let mut tags = HashMap::new();
    for (root, (sum, count)) in middles {
        let target = sample(sum / count, &occluders, &env, &lights);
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

    for (entity, mut transform, _, tag) in &mut meshes {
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
        let near = sample(Vec3::X, &occluders, &env, &red);
        assert!(near.color.x > 0.5 && near.color.y == 0.0, "{near:?}");
        assert!(near.direction.distance(Vec3::NEG_X) < 0.01, "{near:?}");
        let behind = sample(Vec3::X * 3.0, &occluders, &env, &red);
        assert_eq!(behind.color, Vec3::ZERO);
        assert_ne!(behind.pack(), 0, "0 means no light was worked out");
    }

    #[test]
    fn the_sun_is_kept_out_by_a_roof_unless_it_casts_no_shadows() {
        let roof = Mesh::from(Cuboid::new(8.0, 0.2, 8.0));
        let occluders = StaticOccluders::new([(&roof, Affine3A::from_translation(Vec3::Y * 3.0))].into_iter());
        let env = NosEnvironment { sun_direction: Vec3::NEG_Y, ambient_intensity: 0.0, ..default() };
        assert_eq!(sample(Vec3::Y, &occluders, &env, &[]).color, Vec3::ZERO);
        let through = NosEnvironment { sun_shadows: false, ..env };
        assert!(sample(Vec3::Y, &occluders, &through, &[]).color.x > 0.5);
    }
}
