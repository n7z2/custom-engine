//! In-engine vertex lighting baker.
//!
//! For every vertex of every [`StaticGeometry`] mesh it computes
//! ambient (with ray-traced AO) + sun (with shadow ray) + every
//! `Baked`/`Both` point light (with shadow ray), and writes the result into
//! the mesh's `COLOR_0` attribute. [`crate::render::Ps2Material`] then uses
//! the vertex colour as lighting. This is exactly how a lot of PS2 games
//! stored their lighting.
//!
//! Tip: vertex lighting needs vertices! Subdivide floors / walls in Blender
//! (or use `.subdivisions()` on primitives) where you want shadow detail.

use std::{collections::HashSet, time::Instant};

use bevy::{
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility},
    prelude::*,
    render::mesh::VertexAttributeValues,
};

use crate::render::{linear_rgb, LightMobility, Ps2Environment, Ps2PointLight};

pub struct BakePlugin;

impl Plugin for BakePlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<BakeLightingRequest>()
            .init_resource::<BakeSettings>()
            .init_resource::<BakeReport>()
            .init_resource::<BakeCountdown>()
            .add_systems(Startup, bake_on_startup)
            .register_type::<StaticGeometry>()
            .add_systems(
                Update,
                (propagate_static_flag, bake_countdown, bake_vertex_lighting).chain(),
            );
    }
}

/// Marks geometry as static: it receives baked lighting and casts baked
/// shadows. Put it on a glTF scene root and it propagates to every mesh.
#[derive(Component, Default, Clone, Copy, Reflect)]
pub struct StaticGeometry;

/// Send this event to (re)bake all static geometry.
#[derive(Event, Default, Clone, Copy)]
pub struct BakeLightingRequest;

#[derive(Resource, Clone, Debug)]
pub struct BakeSettings {
    /// Hemisphere rays per vertex for ambient occlusion (0 = off).
    pub ao_samples: u32,
    pub ao_distance: f32,
    pub ao_strength: f32,
    /// Offset along the normal to avoid self shadowing.
    pub shadow_bias: f32,
    pub bake_on_startup: bool,
}

impl Default for BakeSettings {
    fn default() -> Self {
        Self {
            ao_samples: 12,
            ao_distance: 2.0,
            ao_strength: 0.8,
            shadow_bias: 0.02,
            bake_on_startup: true,
        }
    }
}

#[derive(Resource, Default, Clone, Debug)]
pub struct BakeReport {
    pub meshes: usize,
    pub vertices: usize,
    pub millis: f32,
}

/// Removes [`StaticGeometry`] from an object and everything it spread to.
pub fn clear_static(world: &mut World, root: Entity) {
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        let Ok(mut entity) = world.get_entity_mut(e) else {
            continue;
        };
        entity.remove::<StaticGeometry>();
        if let Some(children) = entity.get::<Children>() {
            stack.extend(children.iter());
        }
    }
}

fn propagate_static_flag(
    mut commands: Commands,
    new_static: Query<Entity, Added<StaticGeometry>>,
    new_meshes: Query<Entity, (Added<Mesh3d>, Without<StaticGeometry>)>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    statics: Query<(), With<StaticGeometry>>,
    meshes: Query<(), With<Mesh3d>>,
) {
    for root in &new_static {
        for d in children.iter_descendants(root) {
            if meshes.contains(d) && !statics.contains(d) {
                commands.entity(d).insert(StaticGeometry);
            }
        }
    }
    // Meshes that appear later (glTF scenes spawn asynchronously).
    for e in &new_meshes {
        let mut current = e;
        while let Ok(parent) = parents.get(current) {
            current = parent.parent();
            if statics.contains(current) {
                commands.entity(e).insert(StaticGeometry);
                break;
            }
        }
    }
}

/// Requests a bake after N frames (transforms and AABBs of freshly spawned
/// geometry need a couple of frames to exist). Set by startup and by the
/// level loader.
#[derive(Resource, Default, Debug)]
pub struct BakeCountdown(pub Option<u32>);

fn bake_on_startup(settings: Res<BakeSettings>, mut countdown: ResMut<BakeCountdown>) {
    if settings.bake_on_startup {
        countdown.0 = Some(3);
    }
}

fn bake_countdown(
    mut countdown: ResMut<BakeCountdown>,
    mut requests: EventWriter<BakeLightingRequest>,
) {
    match countdown.0 {
        Some(0) => {
            requests.write(BakeLightingRequest);
            countdown.0 = None;
        }
        Some(n) => countdown.0 = Some(n - 1),
        None => {}
    }
}

fn hit_within(
    ray_cast: &mut MeshRayCast,
    origin: Vec3,
    dir: Vec3,
    max_distance: f32,
    settings: &MeshRayCastSettings,
) -> bool {
    let Ok(dir) = Dir3::new(dir) else {
        return false;
    };
    ray_cast
        .cast_ray(Ray3d::new(origin, dir), settings)
        .first()
        .is_some_and(|(_, hit)| hit.distance < max_distance)
}

/// Cosine-weighted hemisphere directions (z = up) on a Fibonacci spiral.
fn hemisphere_dirs(n: u32) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let u = (i as f32 + 0.5) / n as f32;
            let phi = i as f32 * 2.399_963; // golden angle
            let r = u.sqrt();
            Vec3::new(r * phi.cos(), r * phi.sin(), (1.0 - u).sqrt())
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn bake_vertex_lighting(
    mut commands: Commands,
    mut requests: EventReader<BakeLightingRequest>,
    mut ray_cast: MeshRayCast,
    meshes: Res<Assets<Mesh>>,
    statics: Query<(Entity, &Mesh3d, &GlobalTransform), With<StaticGeometry>>,
    lights: Query<(&Ps2PointLight, &GlobalTransform)>,
    env: Res<Ps2Environment>,
    settings: Res<BakeSettings>,
    mut report: ResMut<BakeReport>,
) {
    if requests.is_empty() {
        return;
    }
    requests.clear();
    let start = Instant::now();

    // Only static geometry occludes.
    let static_set: HashSet<Entity> = statics.iter().map(|(e, ..)| e).collect();
    let filter = |e: Entity| static_set.contains(&e);
    let rc_settings = MeshRayCastSettings::default()
        .with_filter(&filter)
        .with_visibility(RayCastVisibility::Any);

    let baked_lights: Vec<(Vec3, Vec3, f32)> = lights
        .iter()
        .filter(|(l, _)| l.mode != LightMobility::Dynamic)
        .map(|(l, t)| (t.translation(), linear_rgb(l.color) * l.intensity, l.range))
        .collect();
    let to_sun = (-env.sun_direction).try_normalize().unwrap_or(Vec3::Y);
    let sun = linear_rgb(env.sun_color) * env.sun_intensity;
    let ambient = linear_rgb(env.ambient_color) * env.ambient_intensity;
    let ao_dirs = hemisphere_dirs(settings.ao_samples);
    let bias = settings.shadow_bias;

    let mut mesh_count = 0;
    let mut vertex_count = 0;

    for (entity, mesh3d, transform) in &statics {
        let Some(mesh) = meshes.get(&mesh3d.0) else {
            continue;
        };
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        let normals: Vec<[f32; 3]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(VertexAttributeValues::Float32x3(n)) => n.clone(),
            _ => vec![[0.0, 1.0, 0.0]; positions.len()],
        };
        let affine = transform.affine();

        let mut colors: Vec<[f32; 4]> = Vec::with_capacity(positions.len());
        for (p, n) in positions.iter().zip(normals.iter()) {
            let wp = affine.transform_point3(Vec3::from(*p));
            let wn = affine
                .matrix3
                .mul_vec3(Vec3::from(*n))
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let origin = wp + wn * bias;

            // Ambient occlusion.
            let mut ao = 1.0;
            if !ao_dirs.is_empty() {
                let (t, b) = wn.any_orthonormal_pair();
                let occluded = ao_dirs
                    .iter()
                    .filter(|d| {
                        let dir = t * d.x + b * d.y + wn * d.z;
                        hit_within(&mut ray_cast, origin, dir, settings.ao_distance, &rc_settings)
                    })
                    .count();
                ao = 1.0 - settings.ao_strength * occluded as f32 / ao_dirs.len() as f32;
            }
            let mut light = ambient * ao;

            // Sun.
            let ndl = wn.dot(to_sun);
            if ndl > 0.0 && !hit_within(&mut ray_cast, origin, to_sun, 1.0e4, &rc_settings) {
                light += sun * ndl;
            }

            // Baked point lights.
            for (lp, lc, range) in &baked_lights {
                let to_light = *lp - wp;
                let d = to_light.length();
                if d >= *range || d < 1e-4 {
                    continue;
                }
                let dir = to_light / d;
                let ndl = wn.dot(dir);
                if ndl <= 0.0 || hit_within(&mut ray_cast, origin, dir, d - bias, &rc_settings) {
                    continue;
                }
                let atten = (1.0 - d / range).clamp(0.0, 1.0);
                light += *lc * ndl * atten * atten;
            }

            let light = light.min(Vec3::splat(2.0));
            colors.push([light.x, light.y, light.z, 1.0]);
        }

        vertex_count += colors.len();
        mesh_count += 1;

        // Meshes are often shared (instanced) – give each baked entity its own copy.
        let mut baked = mesh.clone();
        baked.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        commands.queue(move |world: &mut World| {
            let handle = world.resource_mut::<Assets<Mesh>>().add(baked);
            if let Ok(mut e) = world.get_entity_mut(entity) {
                e.insert(Mesh3d(handle));
            }
        });
    }

    *report = BakeReport {
        meshes: mesh_count,
        vertices: vertex_count,
        millis: start.elapsed().as_secs_f32() * 1000.0,
    };
    info!(
        "Baked vertex lighting: {} meshes, {} vertices in {:.1} ms",
        report.meshes, report.vertices, report.millis
    );
}
