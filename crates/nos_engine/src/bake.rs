//! In-engine vertex lighting baker.
//!
//! For every vertex of every [`StaticGeometry`] mesh it computes
//! ambient (with ray-traced AO) + sun (with shadow ray) + every
//! `Baked`/`Both` point light (with shadow ray), and writes the result into
//! the mesh's `COLOR_0` attribute. [`crate::render::NosMaterial`] then uses
//! the vertex colour as lighting. This is exactly how a lot of PS2 games
//! stored their lighting.
//!
//! Only for per-vertex lighting ([`crate::render::lighting`]): while the
//! picture is lit per pixel a bake asked for waits, and runs once it's lit per
//! vertex again.
//!
//! The sun and ambient light are baked as they are at the sky's time of day, if
//! it has one ([`crate::render::time_of_day`]), and stay so until the next bake.
//!
//! Tip: vertex lighting needs vertices! Subdivide floors / walls in Blender
//! (or use `.subdivisions()` on primitives) where you want shadow detail.

use std::{ops::Range, time::Instant};

use avian3d::parry::{
    math::Point,
    query::{visitors::RayIntersectionsVisitor, Ray, RayCast},
    shape::{FeatureId, TriMesh},
};
use bevy::{
    math::Affine3A,
    platform::collections::HashMap,
    prelude::*,
    render::{
        mesh::{Indices, VertexAttributeValues},
        primitives::Aabb,
    },
    tasks::{ComputeTaskPool, ParallelSlice},
};

use crate::copies::{casts_baked_shadow, ModelCopy};
use crate::render::{
    lighting::{self, casts_shadow, ActiveLightingMethod, CastsNoShadow},
    linear_rgb,
    texture_layers::{self, OwnMesh},
    time_of_day::EnvironmentNow,
    wind::Sways,
    Lamp, LightMobility, NosMaterial, NosPointLight,
};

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
/// shadows. Put it on a glTF scene root and it propagates to every mesh, but not
/// to many copies of one ([`ModelCopy`]), which are lit by themselves.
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
    /// Rays per vertex to collect light reflected by other surfaces (0 = off).
    pub bounce_samples: u32,
    /// 1 is realistic; more fills dark corners.
    pub bounce_strength: f32,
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
            bounce_samples: 64,
            bounce_strength: 1.0,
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
    new_meshes: Query<Entity, (Added<Mesh3d>, Without<StaticGeometry>, Without<ModelCopy>)>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    statics: Query<(), With<StaticGeometry>>,
    meshes: Query<(), (With<Mesh3d>, Without<ModelCopy>)>,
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
    materials: Query<&MeshMaterial3d<NosMaterial>, With<StaticGeometry>>,
    assets: Res<Assets<NosMaterial>>,
    server: Res<AssetServer>,
) {
    let failed = |model: &SceneRoot| {
        server.get_load_state(&model.0).is_some_and(|s| s.is_failed())
    };
    if countdown.0.is_some() && models.iter().any(|model| !failed(model)) {
        return;
    }
    // Their colour is needed for reflected light.
    let texture_loading = |material: &MeshMaterial3d<NosMaterial>| {
        let Some(material) = assets.get(&material.0) else { return false };
        let layers = material.layers.iter().flat_map(|l| l.textures.iter().chain([&l.mask]));
        layers.chain([&material.texture]).flatten().any(|t| server.get_load_state(t).is_some_and(|s| s.is_loading()))
    };
    if countdown.0.is_some() && materials.iter().any(texture_loading) {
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
pub struct StaticOccluders {
    mesh: Option<TriMesh>,
    /// Those of objects that cast shadows, when some don't
    /// ([`CastsNoShadow`]): what's in the way of light. `None`: all of `mesh`.
    blockers: Option<Option<TriMesh>>,
    /// Light each vertex gives off again, in the order of `mesh`.
    bounced: Vec<Vec3>,
    /// Which of `blockers`' triangles are each copy's ([`ModelCopy`]). Copies
    /// stop light but aren't in `mesh`: what they'd give back isn't worked out.
    copies: HashMap<Entity, Range<u32>>,
}

impl StaticOccluders {
    /// Every one of `objects` stops light.
    #[cfg(test)]
    pub(crate) fn new<'a>(objects: impl Iterator<Item = (&'a Mesh, Affine3A)>) -> Self {
        Self { mesh: Self::tri_mesh(objects), blockers: None, bounced: Vec::new(), copies: default() }
    }

    /// Those of `objects` marked true stop light; all of them are seen and give
    /// bounced light. `copies` stop light too, and each knows which of it is its
    /// own ([`StaticOccluders::own`]); all meshes of one come after each other.
    pub(crate) fn with_blockers<'a>(
        objects: impl Iterator<Item = (&'a Mesh, Affine3A, bool)>,
        copies: impl Iterator<Item = (Entity, &'a Mesh, Affine3A)>,
    ) -> Self {
        let objects: Vec<_> = objects.collect();
        let copies: Vec<_> = copies.collect();
        let all = Self::tri_mesh(objects.iter().map(|(mesh, affine, _)| (*mesh, *affine)));
        let mut own: HashMap<Entity, Range<u32>> = default();
        let blockers = (!copies.is_empty() || !objects.iter().all(|(.., blocks)| *blocks)).then(|| {
            let blocking = objects.iter().filter(|(.., blocks)| *blocks).map(|(mesh, affine, _)| (*mesh, *affine));
            let mut first = blocking.clone().map(|(mesh, _)| triangle_count(mesh)).sum::<u32>();
            for (copy, mesh, _) in &copies {
                let end = first + triangle_count(mesh);
                own.entry(*copy).or_insert(first..end).end = end;
                first = end;
            }
            Self::tri_mesh(blocking.chain(copies.iter().map(|(_, mesh, affine)| (*mesh, *affine))))
        });
        Self { mesh: all, blockers, bounced: Vec::new(), copies: own }
    }

    fn tri_mesh<'a>(objects: impl Iterator<Item = (&'a Mesh, Affine3A)>) -> Option<TriMesh> {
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
        (!triangles.is_empty()).then(|| TriMesh::new(points, triangles))
    }

    /// A copy's own triangles among what stops light, if it casts shadows.
    pub(crate) fn own(&self, copy: Entity) -> Option<&Range<u32>> {
        self.copies.get(&copy)
    }

    /// [`StaticOccluders::hit_within`], without the triangles that are its `own`.
    pub(crate) fn hit_within_but(&self, origin: Vec3, dir: Vec3, max_distance: f32, own: Option<&Range<u32>>) -> bool {
        let (Some(own), Some(Some(blockers))) = (own, &self.blockers) else {
            return self.hit_within(origin, dir, max_distance);
        };
        let ray = Ray::new(origin.to_array().into(), dir.to_array().into());
        let mut hit = false;
        let mut reached = |triangle: &u32| {
            hit = !own.contains(triangle) && blockers.triangle(*triangle).intersects_local_ray(&ray, max_distance);
            !hit
        };
        blockers.qbvh().traverse_depth_first(&mut RayIntersectionsVisitor::new(&ray, max_distance, &mut reached));
        hit
    }

    /// Whether something that casts shadows is within `max_distance` along `dir`.
    pub fn hit_within(&self, origin: Vec3, dir: Vec3, max_distance: f32) -> bool {
        let ray = Ray::new(origin.to_array().into(), dir.to_array().into());
        let blockers = match &self.blockers {
            Some(some) => some.as_ref(),
            None => self.mesh.as_ref(),
        };
        blockers.is_some_and(|mesh| mesh.intersects_local_ray(&ray, max_distance))
    }

    /// Light coming from direction `dir` off the first surface there, or `None`
    /// if there's only sky.
    pub fn bounced_light(&self, origin: Vec3, dir: Vec3) -> Option<Vec3> {
        let mesh = self.mesh.as_ref()?;
        let ray = Ray::new(origin.to_array().into(), dir.to_array().into());
        let hit = mesh.cast_local_ray_and_get_normal(&ray, 1.0e4, false)?;
        let FeatureId::Face(face) = hit.feature else {
            return Some(Vec3::ZERO);
        };
        // Back sides are numbered after all the front ones: nothing to see.
        let Some(triangle) = mesh.indices().get(face as usize) else {
            return Some(Vec3::ZERO);
        };
        let at = |i: u32| self.bounced.get(i as usize).copied().unwrap_or_default();
        Some((at(triangle[0]) + at(triangle[1]) + at(triangle[2])) / 3.0)
    }
}

/// How many triangles of a mesh [`StaticOccluders::tri_mesh`] takes.
fn triangle_count(mesh: &Mesh) -> u32 {
    match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(positions)) => triangles_of(mesh, positions.len()).count() as u32,
        _ => 0,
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

/// Light is baked into the mesh it shows: its vertex colours are that light.
#[derive(Component)]
pub(crate) struct LightBaked;

/// The average of a picture's pixels, sRGB, if it's known.
fn average_pixel(image: Option<&Handle<Image>>, images: &Assets<Image>) -> Option<[u8; 4]> {
    // The last mipmap is a single pixel.
    let image = images.get(image?).filter(|image| image.texture_descriptor.mip_level_count > 1)?;
    image.data.as_ref()?.last_chunk::<4>().copied()
}

/// Average colour of a material, linear: one for the whole mesh, or with texture
/// layers painted on it, one for each vertex.
fn average_colors(material: &NosMaterial, mesh: &Mesh, images: &Assets<Image>) -> Vec<Vec3> {
    let average = |texture: Option<&Handle<Image>>| {
        average_pixel(texture, images).map_or(Vec3::ONE, |p| linear_rgb(Color::srgb_u8(p[0], p[1], p[2])))
    };
    let (tint, own) = (linear_rgb(material.base_color), average(material.texture.as_ref()));
    let Some(layers) = &material.layers else { return vec![tint * own] };
    let painted = layers.textures.each_ref().map(|t| average(t.as_ref()));
    let blended = |weights: [u8; 4]| {
        let shares = texture_layers::shares(Vec3::new(weights[0] as f32, weights[1] as f32, weights[2] as f32) / 255.0, layers);
        let over: Vec3 = (0..painted.len()).map(|i| painted[i] * shares[i]).sum();
        tint * (own * (1.0 - shares.element_sum()) + over)
    };
    if layers.mask.is_some() {
        return vec![blended(average_pixel(layers.mask.as_ref(), images).unwrap_or_default())];
    }
    match mesh.attribute(texture_layers::PAINTED_WEIGHTS) {
        Some(VertexAttributeValues::Unorm8x4(weights)) => weights.iter().copied().map(blended).collect(),
        _ => vec![tint * own],
    }
}

/// One mesh on its way through the baker.
struct Surface {
    entity: Entity,
    mesh: Handle<Mesh>,
    normals: Vec<[f32; 3]>,
    /// Where rays start, and the normal there, in the world.
    vertices: Vec<(Vec3, Vec3)>,
    /// Of each vertex, or one for all ([`average_colors`]).
    colors: Vec<Vec3>,
}

/// Spreads work over all processor cores.
fn per_vertex(surface: &Surface, light: impl Fn(Vec3, Vec3) -> Vec3 + Sync) -> Vec<Vec3> {
    let pool = ComputeTaskPool::get_or_init(Default::default);
    surface
        .vertices
        .par_chunk_map(pool, 64, |_, chunk| {
            chunk.iter().map(|(at, normal)| light(*at, *normal)).collect::<Vec<_>>()
        })
        .concat()
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn bake_vertex_lighting(
    mut commands: Commands,
    mut requests: EventReader<BakeLightingRequest>,
    meshes: Res<Assets<Mesh>>,
    materials: Res<Assets<NosMaterial>>,
    images: Res<Assets<Image>>,
    statics: Query<
        (Entity, &Mesh3d, &GlobalTransform, Option<&MeshMaterial3d<NosMaterial>>),
        With<StaticGeometry>,
    >,
    lights: Query<(&NosPointLight, &GlobalTransform)>,
    env: EnvironmentNow,
    settings: Res<BakeSettings>,
    mut report: ResMut<BakeReport>,
    method: Option<Res<ActiveLightingMethod>>,
    switched_off: Query<(), With<CastsNoShadow>>,
    parents: Query<&ChildOf>,
    baked_before: Query<(), With<LightBaked>>,
    (copies, stays): (Query<(Entity, &ModelCopy, &Mesh3d, &GlobalTransform, &Aabb, Option<&Sways>)>, Query<(), With<StaticGeometry>>),
    mut waiting: Local<bool>,
) {
    if !requests.is_empty() {
        requests.clear();
        *waiting = true;
    }
    // Lit per pixel, nothing uses baked light: it waits until it does.
    if !*waiting || lighting::per_pixel(method) {
        return;
    }
    *waiting = false;
    let start = Instant::now();
    let bias = settings.shadow_bias;

    // Only static geometry occludes, and only what casts shadows stops light;
    // copies that do are in its way too ([`crate::copies`]).
    let mut shading: Vec<_> = copies
        .iter()
        .filter(|(_, copy, _, at, bounds, sways)| stays.contains(copy.object) && casts_baked_shadow(Sways::at_rest(*sways, bounds), at))
        .filter(|(entity, ..)| casts_shadow(*entity, &switched_off, &parents))
        .filter_map(|(_, copy, mesh, at, ..)| Some((copy.copy(), meshes.get(&mesh.0)?, at.affine())))
        .collect();
    shading.sort_by_key(|(copy, ..)| *copy);
    let objects = statics.iter().filter_map(|(entity, mesh, transform, _)| {
        Some((meshes.get(&mesh.0)?, transform.affine(), casts_shadow(entity, &switched_off, &parents)))
    });
    let mut occluders = StaticOccluders::with_blockers(objects, shading.into_iter());
    // The same meshes in the same order.
    let surfaces: Vec<Surface> = statics
        .iter()
        .filter_map(|(entity, mesh3d, transform, material)| {
            let mesh = meshes.get(&mesh3d.0)?;
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                return None;
            };
            let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
                Some(VertexAttributeValues::Float32x3(n)) => n.clone(),
                _ => vec![[0.0, 1.0, 0.0]; positions.len()],
            };
            let affine = transform.affine();
            let world: Vec<Vec3> = positions
                .iter()
                .map(|p| affine.transform_point3(Vec3::from(*p)))
                .collect();
            let steps = steps_inward(&world, triangles_of(mesh, world.len()));
            let vertices = world
                .into_iter()
                .zip(steps)
                .zip(&normals)
                .map(|((at, step), n)| {
                    let normal = affine.matrix3.mul_vec3(Vec3::from(*n));
                    let normal = normal.try_normalize().unwrap_or(Vec3::Y);
                    (at + step + normal * bias, normal)
                })
                .collect();
            let colors = material
                .and_then(|m| materials.get(&m.0))
                .map_or_else(|| vec![Vec3::ONE], |m| average_colors(m, mesh, &images));
            Some(Surface { entity, mesh: mesh3d.0.clone(), normals, vertices, colors })
        })
        .collect();

    let lamps: Vec<Lamp> = lights
        .iter()
        .filter(|(l, _)| l.mode != LightMobility::Dynamic)
        .map(|(l, t)| Lamp::new(l, t))
        .collect();
    let to_sun = (-env.sun_direction).try_normalize().unwrap_or(Vec3::Y);
    let sun = linear_rgb(env.sun_color) * env.sun_intensity;
    let ambient = linear_rgb(env.ambient_color) * env.ambient_intensity;
    let ao_dirs = hemisphere_dirs(if ambient == Vec3::ZERO { 0 } else { settings.ao_samples });
    let spread = disc(settings.shadow_samples.max(1));
    let samples = spread.len() as f32;

    // Light straight from the lamps and the sun.
    let direct: Vec<Vec<Vec3>> = surfaces
        .iter()
        .map(|surface| {
            per_vertex(surface, |origin, normal| {
                // Where shadow rays start: around the vertex, but not past a
                // wall it touches.
                let (t, b) = normal.any_orthonormal_pair();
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

                let mut light = Vec3::ZERO;
                let facing = normal.dot(to_sun);
                if facing > 0.0 && sun != Vec3::ZERO {
                    let blocked = if env.sun_shadows {
                        starts.iter().filter(|s| occluders.hit_within(**s, to_sun, 1.0e4)).count()
                    } else {
                        0
                    };
                    light += sun * facing * (1.0 - blocked as f32 / samples);
                }
                for lamp in &lamps {
                    if (lamp.position - origin).length() > lamp.range + lamp.axis.length() {
                        continue;
                    }
                    let (lt, lb) =
                        (lamp.position - origin).normalize_or(Vec3::Y).any_orthonormal_pair();
                    for (i, start) in starts.iter().enumerate() {
                        // Spread over the lamp, in another order than the starts
                        // so the two don't line up.
                        let j = (i * 7 + 3) % starts.len();
                        let p = spread[j] * settings.light_radius;
                        let along = (j as f32 + 0.5) / samples * 2.0 - 1.0;
                        let source = lamp.position + lamp.axis * along + lt * p.x + lb * p.y;

                        let facing = normal.dot((source - origin).normalize_or_zero());
                        if facing <= 0.0 {
                            continue;
                        }
                        let way = source - *start;
                        let length = way.length().max(1e-4);
                        if lamp.shadows && occluders.hit_within(*start, way / length, length - bias) {
                            continue;
                        }
                        light += lamp.reaching(origin - source) * facing / samples;
                    }
                }
                light
            })
        })
        .collect();

    // Light reflected once by everything else, and what's left of the ambient.
    occluders.bounced = surfaces
        .iter()
        .zip(&direct)
        .flat_map(|(surface, light)| {
            let colors = surface.colors.iter().chain(std::iter::repeat(&surface.colors[0]));
            light.iter().zip(colors).map(|(light, color)| *light * *color)
        })
        .collect();
    let bounce_dirs = hemisphere_dirs(settings.bounce_samples);
    for (surface, direct) in surfaces.iter().zip(&direct) {
        let indirect = per_vertex(surface, |origin, normal| {
            let (t, b) = normal.any_orthonormal_pair();
            let turn = |d: &Vec3| t * d.x + b * d.y + normal * d.z;
            let mut light = ambient;
            if !ao_dirs.is_empty() {
                let occluded = ao_dirs
                    .iter()
                    .filter(|d| occluders.hit_within(origin, turn(d), settings.ao_distance))
                    .count();
                light *= 1.0 - settings.ao_strength * occluded as f32 / ao_dirs.len() as f32;
            }
            let reflected: Vec3 =
                bounce_dirs.iter().filter_map(|d| occluders.bounced_light(origin, turn(d))).sum();
            light + reflected * settings.bounce_strength / bounce_dirs.len().max(1) as f32
        });
        let colors: Vec<[f32; 4]> = direct
            .iter()
            .zip(indirect)
            .map(|(direct, indirect)| {
                (*direct + indirect).min(Vec3::splat(2.0)).extend(1.0).to_array()
            })
            .collect();

        // Meshes are often shared (instanced) – give each baked entity its own copy.
        let Some(mut baked) = meshes.get(&surface.mesh).cloned() else {
            continue;
        };
        let brightness: Vec<f32> = colors.iter().map(|c| c[0] + c[1] + c[2]).collect();
        turn_diagonals(&mut baked, &brightness, &surface.normals);
        // Colours painted in its file make way for the light: kept, for texture
        // layers chosen later.
        let own = !baked_before.contains(surface.entity) && texture_layers::painted_weights(&baked).is_some();
        let own = own.then(|| OwnMesh(surface.mesh.clone()));
        baked.remove_attribute(texture_layers::SECOND_COLORS);
        baked.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        let entity = surface.entity;
        commands.queue(move |world: &mut World| {
            let handle = world.resource_mut::<Assets<Mesh>>().add(baked);
            if let Ok(mut e) = world.get_entity_mut(entity) {
                e.insert((Mesh3d(handle), LightBaked));
                if let Some(own) = own {
                    e.insert(own);
                }
            }
        });
    }
    let mesh_count = surfaces.len();
    let vertex_count = surfaces.iter().map(|s| s.vertices.len()).sum();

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
    use crate::render::NosEnvironment;

    #[test]
    fn a_bake_waits_while_the_picture_is_lit_per_pixel() {
        use crate::render::lighting::LightingMethod;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<NosMaterial>()
            .init_asset::<Image>()
            .init_resource::<NosEnvironment>()
            .init_resource::<BakeSettings>()
            .init_resource::<BakeReport>()
            .insert_resource(ActiveLightingMethod(LightingMethod::PerPixel))
            .add_event::<BakeLightingRequest>()
            .add_systems(Update, bake_vertex_lighting);
        app.world_mut().send_event(BakeLightingRequest);
        app.update();
        app.update();
        assert!(!app.world().contains_resource::<StaticOccluders>(), "nothing baked per pixel");

        app.world_mut().resource_mut::<ActiveLightingMethod>().0 = LightingMethod::PerVertex;
        app.update();
        assert!(app.world().contains_resource::<StaticOccluders>(), "baked once lit per vertex again");
        app.world_mut().remove_resource::<StaticOccluders>();
        app.update();
        assert!(!app.world().contains_resource::<StaticOccluders>(), "only once");
    }

    #[test]
    fn the_sun_is_baked_with_shadows_unless_the_level_says_not() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<NosMaterial>()
            .init_asset::<Image>()
            .insert_resource(NosEnvironment { sun_direction: Vec3::NEG_Y, ambient_intensity: 0.0, ..default() })
            .init_resource::<BakeSettings>()
            .init_resource::<BakeReport>()
            .add_event::<BakeLightingRequest>()
            .add_systems(Update, bake_vertex_lighting);
        let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
        let ground = meshes.add(Plane3d::default().mesh().size(2.0, 2.0));
        let roof = meshes.add(Cuboid::new(8.0, 0.2, 8.0));
        let floor = app.world_mut().spawn((StaticGeometry, Mesh3d(ground), GlobalTransform::IDENTITY)).id();
        app.world_mut().spawn((StaticGeometry, Mesh3d(roof), GlobalTransform::from_xyz(0.0, 3.0, 0.0)));
        let baked = |app: &mut App, shadows: bool| {
            app.world_mut().resource_mut::<NosEnvironment>().sun_shadows = shadows;
            app.world_mut().send_event(BakeLightingRequest);
            app.update();
            let mesh = app.world().get::<Mesh3d>(floor).unwrap();
            let mesh = app.world().resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
            let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!() };
            colors[0][0]
        };
        let under_roof = baked(&mut app, true);
        let through = baked(&mut app, false);
        assert!(under_roof < 0.1 && through > 0.8, "{under_roof} under the roof, {through} with no shadows");
        // With a time of day, the sun as it is then.
        let level = app.world().resource::<NosEnvironment>().clone();
        let mut at = |hours| {
            let day = crate::render::time_of_day::day_at(hours, &default(), &level);
            app.insert_resource(crate::render::time_of_day::DayNow(Some(day)));
            baked(&mut app, false)
        };
        let (noon, night) = (at(12.0), at(0.0));
        assert!(noon > 0.2 && night < noon * 0.3, "{noon} at noon, {night} at midnight");
    }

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
    fn what_casts_no_shadow_lets_light_through_but_is_seen() {
        let floor = Mesh::from(Plane3d::default().mesh().size(4.0, 4.0));
        let shelf = Mesh::from(Cuboid::new(1.0, 0.1, 1.0));
        let up = Affine3A::from_translation(Vec3::Y);
        let mut world = StaticOccluders::with_blockers([(&floor, Affine3A::IDENTITY, true), (&shelf, up, false)].into_iter(), std::iter::empty());
        let above_floor = Vec3::Y * 0.1;
        assert!(!world.hit_within(above_floor, Vec3::Y, 10.0), "the shelf casts no shadow");
        assert!(world.hit_within(Vec3::Y * 3.0, Vec3::NEG_Y, 10.0), "the floor does");
        world.bounced = vec![Vec3::X; 4 + 24];
        assert!(world.bounced_light(above_floor, Vec3::Y).is_some(), "the shelf is still there to bounce light");
        let none_block = StaticOccluders::with_blockers([(&shelf, up, false)].into_iter(), std::iter::empty());
        assert!(!none_block.hit_within(Vec3::ZERO, Vec3::Y, 10.0));
        let all_block = StaticOccluders::with_blockers([(&shelf, up, true)].into_iter(), std::iter::empty());
        assert!(all_block.blockers.is_none() && all_block.hit_within(Vec3::ZERO, Vec3::Y, 10.0));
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

    #[test]
    fn light_bounces_off_front_sides_only() {
        let floor = Mesh::from(Plane3d::default().mesh().size(4.0, 4.0));
        let mut world = StaticOccluders::new([(&floor, Affine3A::IDENTITY)].into_iter());
        world.bounced = vec![Vec3::X; 4];
        let off = |y: f32, dir| world.bounced_light(Vec3::new(0.3, y, 0.2), dir);
        assert!(off(1.0, Vec3::NEG_Y).unwrap().abs_diff_eq(Vec3::X, 1e-5));
        assert_eq!(off(-1.0, Vec3::Y), Some(Vec3::ZERO), "from below");
        assert_eq!(off(1.0, Vec3::Y), None, "sky");
    }
}
