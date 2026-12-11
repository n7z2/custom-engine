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

use std::time::Instant;

use avian3d::parry::{
    math::Point,
    query::{Ray, RayCast},
    shape::TriMesh,
};
use bevy::{
    math::Affine3A,
    prelude::*,
    render::mesh::{Indices, VertexAttributeValues},
    tasks::{ComputeTaskPool, ParallelSlice},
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
    /// Shadow rays per vertex and light. They start spread around the vertex
    /// and end spread over the lamp, which gives soft edges instead of spikes.
    pub shadow_samples: u32,
    /// How far around a vertex they start, in metres: about the distance
    /// between vertices.
    pub shadow_spread: f32,
    /// Size of the lamps, in metres. Larger is softer.
    pub light_radius: f32,
    pub bake_on_startup: bool,
}

impl Default for BakeSettings {
    fn default() -> Self {
        Self {
            ao_samples: 12,
            ao_distance: 2.0,
            ao_strength: 0.8,
            shadow_bias: 0.02,
            shadow_samples: 24,
            shadow_spread: 0.18,
            light_radius: 0.1,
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
/// geometry need a couple of frames to exist), counted from when all static
/// models have loaded. Set by startup and by the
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
    models: Query<&SceneRoot, (With<StaticGeometry>, Without<Children>)>,
    server: Res<AssetServer>,
) {
    let failed = |model: &SceneRoot| {
        server.get_load_state(&model.0).is_some_and(|s| s.is_failed())
    };
    if countdown.0.is_some() && models.iter().any(|model| !failed(model)) {
        return;
    }
    match countdown.0 {
        Some(0) => {
            requests.write(BakeLightingRequest);
            countdown.0 = None;
        }
        Some(n) => countdown.0 = Some(n - 1),
        None => {}
    }
}

/// Every static triangle in the level, for asking whether something is in the
/// way. Exists after the first bake.
#[derive(Resource)]
pub struct StaticOccluders(Option<TriMesh>);

impl StaticOccluders {
    pub(crate) fn new<'a>(objects: impl Iterator<Item = (&'a Mesh, Affine3A)>) -> Self {
        let (mut points, mut triangles) = (vec![], vec![]);
        for (mesh, affine) in objects {
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                continue;
            };
            let first = points.len() as u32;
            points.extend(
                positions
                    .iter()
                    .map(|p| Point::from(affine.transform_point3(Vec3::from(*p)).to_array())),
            );
            triangles.extend(triangles_of(mesh, positions.len()).map(|t| t.map(|i| i + first)));
        }
        // `TriMesh` doesn't allow an empty one.
        Self((!triangles.is_empty()).then(|| TriMesh::new(points, triangles)))
    }

    pub fn hit_within(&self, origin: Vec3, dir: Vec3, max_distance: f32) -> bool {
        let ray = Ray::new(origin.to_array().into(), dir.to_array().into());
        self.0
            .as_ref()
            .is_some_and(|mesh| mesh.intersects_local_ray(&ray, max_distance))
    }
}

fn triangles_of(mesh: &Mesh, vertices: usize) -> impl Iterator<Item = [u32; 3]> {
    let indices: Vec<u32> = match mesh.indices() {
        Some(indices) => indices.iter().map(|i| i as u32).collect(),
        None => (0..vertices as u32).collect(),
    };
    (0..indices.len() / 3).map(move |t| [indices[t * 3], indices[t * 3 + 1], indices[t * 3 + 2]])
}

/// For each vertex, a small step towards the middle of its triangles. Vertices
/// on the rim of a wall touch the ceiling, or lie inside it, and would see
/// light from the other side.
fn steps_inward(positions: &[Vec3], triangles: impl Iterator<Item = [u32; 3]>) -> Vec<Vec3> {
    let mut steps = vec![(Vec3::ZERO, 0.0); positions.len()];
    for triangle in triangles {
        let corners = triangle.map(|i| positions[i as usize]);
        let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
        for (i, corner) in triangle.into_iter().zip(corners) {
            let step = &mut steps[i as usize];
            *step = (step.0 + middle - corner, step.1 + 1.0);
        }
    }
    steps
        .into_iter()
        .map(|(sum, count)| (sum / f32::max(count, 1.0)).clamp_length_max(0.04))
        .collect()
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

/// Points spread evenly over a disc of radius 1.
fn disc(n: u32) -> Vec<Vec2> {
    (0..n)
        .map(|i| {
            let (sin, cos) = (i as f32 * 2.399_963).sin_cos(); // golden angle
            Vec2::new(cos, sin) * ((i as f32 + 0.5) / n as f32).sqrt()
        })
        .collect()
}

/// Cuts each square of a grid along its shadow's edge instead of across it,
/// which would show as a spike. `light` is the brightness of each vertex.
fn turn_diagonals(mesh: &mut Mesh, light: &[f32], normals: &[[f32; 3]]) {
    let Some(Indices::U32(indices)) = mesh.indices_mut() else {
        return;
    };
    for square in indices.chunks_exact_mut(6) {
        let [a, b, c, a2, c2, d] = *square else { continue };
        let flat = [b, c, d].iter().all(|i| normals[*i as usize] == normals[a as usize]);
        if a != a2 || c != c2 || !flat {
            continue; // not the two halves of a square
        }
        let difference = |i: u32, j: u32| (light[i as usize] - light[j as usize]).abs();
        if difference(b, d) < difference(a, c) {
            square.copy_from_slice(&[a, b, d, b, c, d]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn bake_vertex_lighting(
    mut commands: Commands,
    mut requests: EventReader<BakeLightingRequest>,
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
    let occluders = StaticOccluders::new(
        statics
            .iter()
            .filter_map(|(_, mesh, transform)| Some((meshes.get(&mesh.0)?, transform.affine()))),
    );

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
    let spread = disc(settings.shadow_samples.max(1));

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

        let world: Vec<Vec3> = positions
            .iter()
            .map(|p| affine.transform_point3(Vec3::from(*p)))
            .collect();
        let steps = steps_inward(&world, triangles_of(mesh, world.len()));

        let vertices: Vec<_> = world.into_iter().zip(steps).zip(normals.iter()).collect();
        let light_at = |((wp, step), n): &((Vec3, Vec3), &[f32; 3])| {
            let wn = affine
                .matrix3
                .mul_vec3(Vec3::from(**n))
                .try_normalize()
                .unwrap_or(Vec3::Y);
            let origin = *wp + *step + wn * bias;

            // Ambient occlusion.
            let mut ao = 1.0;
            if !ao_dirs.is_empty() {
                let (t, b) = wn.any_orthonormal_pair();
                let occluded = ao_dirs
                    .iter()
                    .filter(|d| {
                        let dir = t * d.x + b * d.y + wn * d.z;
                        occluders.hit_within(origin, dir, settings.ao_distance)
                    })
                    .count();
                ao = 1.0 - settings.ao_strength * occluded as f32 / ao_dirs.len() as f32;
            }
            let mut light = ambient * ao;

            // Where shadow rays start: around the vertex, but not past a
            // wall it touches.
            let (t, b) = wn.any_orthonormal_pair();
            let starts: Vec<Vec3> = spread
                .iter()
                .map(|p| {
                    let offset = (t * p.x + b * p.y) * settings.shadow_spread;
                    let length = offset.length();
                    if occluders.hit_within(origin, offset / length, length + bias) {
                        origin
                    } else {
                        origin + offset
                    }
                })
                .collect();
            // Share of rays that arrive; `end` gives a ray's direction and length.
            let visible = |end: &dyn Fn(usize, Vec3) -> (Vec3, f32)| {
                let arrived = starts.iter().enumerate().filter(|(i, start)| {
                    let (dir, length) = end(*i, **start);
                    !occluders.hit_within(**start, dir, length)
                });
                arrived.count() as f32 / starts.len() as f32
            };

            // Sun.
            let ndl = wn.dot(to_sun);
            if ndl > 0.0 {
                light += sun * ndl * visible(&|_, _| (to_sun, 1.0e4));
            }

            // Baked point lights.
            for (lp, lc, range) in &baked_lights {
                let to_light = *lp - origin;
                let d = to_light.length();
                if d >= *range || d < 1e-4 {
                    continue;
                }
                let dir = to_light / d;
                let ndl = wn.dot(dir);
                if ndl <= 0.0 {
                    continue;
                }
                let atten = (1.0 - d / range).clamp(0.0, 1.0);
                // The lamp as a disc facing the vertex. Another order than the
                // starts, so the two don't line up.
                let (lt, lb) = dir.any_orthonormal_pair();
                let seen = visible(&|i, start| {
                    let p = spread[(i * 7 + 3) % spread.len()] * settings.light_radius;
                    let way = *lp + lt * p.x + lb * p.y - start;
                    let length = way.length().max(1e-4);
                    (way / length, length - bias)
                });
                light += *lc * ndl * atten * atten * seen;
            }

            let light = light.min(Vec3::splat(2.0));
            [light.x, light.y, light.z, 1.0]
        };
        // On all processor cores.
        let pool = ComputeTaskPool::get_or_init(Default::default);
        let colors: Vec<[f32; 4]> = vertices
            .par_chunk_map(pool, 64, |_, chunk| chunk.iter().map(light_at).collect::<Vec<_>>())
            .concat();

        vertex_count += colors.len();
        mesh_count += 1;

        // Meshes are often shared (instanced) – give each baked entity its own copy.
        let mut baked = mesh.clone();
        let brightness: Vec<f32> = colors.iter().map(|c| c[0] + c[1] + c[2]).collect();
        turn_diagonals(&mut baked, &brightness, &normals);
        baked.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        commands.queue(move |world: &mut World| {
            let handle = world.resource_mut::<Assets<Mesh>>().add(baked);
            if let Ok(mut e) = world.get_entity_mut(entity) {
                e.insert(Mesh3d(handle));
            }
        });
    }

    commands.insert_resource(occluders);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_light_leaks_where_walls_meet_the_ceiling() {
        // A wall whose top edge is exactly at the ceiling's underside.
        let wall = Mesh::from(Cuboid::new(4.0, 2.0, 0.2));
        let ceiling = Mesh::from(Cuboid::new(8.0, 0.2, 8.0));
        let objects = [
            (&wall, Affine3A::from_translation(Vec3::Y)),
            (&ceiling, Affine3A::from_translation(Vec3::Y * 2.1)),
        ];
        let occluders = StaticOccluders::new(objects.into_iter());
        let corners = [Vec3::new(-2.0, 2.0, 0.1), Vec3::new(2.0, 2.0, 0.1), Vec3::new(0.0, 0.0, 0.1)];
        let steps = steps_inward(&corners, [[0, 1, 2]].into_iter());
        for (corner, step) in corners.into_iter().zip(steps) {
            let origin = corner + step + Vec3::Z * 0.02;
            assert!(occluders.hit_within(origin, Vec3::Y, 10.0), "{corner}");
            assert!(!occluders.hit_within(origin, Vec3::Z, 10.0), "{corner}");
        }
        let nothing = StaticOccluders::new(std::iter::empty());
        assert!(!nothing.hit_within(Vec3::ZERO, Vec3::Y, 10.0));
    }

    #[test]
    fn squares_are_cut_along_the_shadow() {
        use bevy::{asset::RenderAssetUsages, render::mesh::PrimitiveTopology};
        let square = |light: [f32; 4]| {
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
            turn_diagonals(&mut mesh, &light, &[[0.0, 1.0, 0.0]; 4]);
            mesh.indices().unwrap().iter().collect::<Vec<_>>()
        };
        assert_eq!(square([0.0, 1.0, 1.0, 1.0]), [0, 1, 3, 1, 2, 3], "corner 0 in shadow");
        assert_eq!(square([1.0, 0.0, 1.0, 1.0]), [0, 1, 2, 0, 2, 3], "corner 1 in shadow");
    }
}
