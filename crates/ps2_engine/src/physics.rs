//! Level collision, on top of `avian3d`.
//!
//! In Play mode every mesh of a level object gets an exact static collider
//! (a separate, unnamed [`WorldCollider`] entity that follows the mesh), so
//! nothing has to be set up by hand. Leaving Play mode removes them again and
//! pauses the simulation: the editor never pays for physics.
//!
//! Objects with a [`PhysicsProp`] (crates, barrels...) are simulated instead:
//! each gets a [`PropBody`] whose movement is copied to the object, and Stop
//! puts the object back where it was.
//!
//! The player and skinned meshes are skipped. To query the world use avian's
//! `SpatialQuery`, once [`CollisionReady::is_ready`].

use avian3d::prelude::{
    AngularVelocity, Collider, ColliderDensity, ComputeMassProperties3d, ExternalImpulse,
    LinearVelocity, Physics, PhysicsPlugins, PhysicsTime, Position, RigidBody, Rotation,
    TransformInterpolation, TrimeshFlags,
};
use bevy::{
    asset::UntypedAssetId,
    prelude::*,
    render::mesh::{skinning::SkinnedMesh, VertexAttributeValues},
    transform::TransformSystem,
};
use serde::{Deserialize, Serialize};

use crate::{
    actor::StopSet,
    anim::AnimatedModel,
    character::Character,
    level::{LevelObject, ObjectKind, Shape},
    shadows::BlobShadowDecal,
    EngineMode,
};

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .init_resource::<CollisionReady>()
            .add_systems(OnEnter(EngineMode::Playing), start_physics)
            .add_systems(OnExit(EngineMode::Playing), stop_physics.in_set(StopSet::Cleanup))
            .add_systems(FixedLast, count_physics_steps)
            .add_systems(
                PostUpdate,
                (
                    move_props.before(TransformSystem::TransformPropagate),
                    (follow_sources, check_loaded, build_props, build_colliders)
                        .chain()
                        .after(TransformSystem::TransformPropagate),
                )
                    .run_if(in_state(EngineMode::Playing)),
            );
        app.world_mut().resource_mut::<Time<Physics>>().pause();
    }
}

/// Collision for one level mesh.
#[derive(Component, Clone, Copy, Debug)]
pub struct WorldCollider {
    pub source: Entity,
}

/// On every collider: the mesh, prop or character it stands for. Query this with
/// the entity a `SpatialQuery` hit.
#[derive(Component, Clone, Copy, Debug)]
pub struct ColliderOwner(pub Entity);

/// Falling this far below its start puts an object (or the player) back there.
pub const FALL_LIMIT: f32 = 50.0;

/// Makes a level object move physically while playing: it falls, tumbles and
/// can be pushed. Goes on the object's root.
#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhysicsProp {
    /// Kilograms.
    pub mass: f32,
}

impl Default for PhysicsProp {
    fn default() -> Self {
        Self { mass: 30.0 }
    }
}

/// The simulated body of a [`PhysicsProp`], a separate entity.
#[derive(Component, Clone, Copy, Debug)]
pub struct PropBody {
    pub source: Entity,
    /// Where the object was when play started.
    pub start: Transform,
}

/// On meshes that need no more attention: they got a collider, or never will.
#[derive(Component)]
struct ColliderBuilt;

/// On [`PhysicsProp`] objects once their meshes are loaded.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum PropState {
    Simulated,
    /// Can't be simulated (flat, so no volume): stays solid like the rest of
    /// the level.
    Solid,
}

/// Whether the level can be walked on yet. Counts physics steps since colliders were last added. New colliders can only be
/// hit after a step, and models may still be loading when play starts, so wait
/// for this before letting things fall.
#[derive(Resource, Default, Debug)]
pub struct CollisionReady {
    /// Everything in the level has loaded since Play started (or took longer
    /// than [`MAX_LOADING_SECONDS`]).
    loaded: bool,
    waited: f32,
    steps: u32,
}

impl CollisionReady {
    pub fn is_ready(&self) -> bool {
        self.loaded && self.steps >= 2
    }
}

/// Play anyway after this long, in case something never loads.
const MAX_LOADING_SECONDS: f32 = 10.0;

fn start_physics(mut time: ResMut<Time<Physics>>, mut ready: ResMut<CollisionReady>) {
    time.unpause();
    *ready = CollisionReady::default();
}

fn stop_physics(
    mut commands: Commands,
    mut time: ResMut<Time<Physics>>,
    colliders: Query<Entity, Or<(With<WorldCollider>, With<PropBody>)>>,
    props: Query<&PropBody>,
    mut transforms: Query<&mut Transform>,
    built: Query<Entity, Or<(With<ColliderBuilt>, With<PropState>)>>,
) {
    time.pause();
    for prop in &props {
        if let Ok(mut transform) = transforms.get_mut(prop.source) {
            *transform = prop.start;
        }
    }
    for e in &colliders {
        commands.entity(e).despawn();
    }
    for e in &built {
        commands.entity(e).remove::<(ColliderBuilt, PropState)>();
    }
}

fn count_physics_steps(mut ready: ResMut<CollisionReady>) {
    ready.steps = ready.steps.saturating_add(1);
}

/// Holds [`CollisionReady`] back until the level's models have appeared.
fn check_loaded(
    mut ready: ResMut<CollisionReady>,
    time: Res<Time>,
    server: Res<AssetServer>,
    objects: Query<
        (&LevelObject, Option<&Children>, Option<&SceneRoot>, Option<&AnimatedModel>),
        Without<ChildOf>,
    >,
) {
    if ready.loaded {
        return;
    }
    let failed = |id: UntypedAssetId| server.get_load_state(id).is_some_and(|s| s.is_failed());
    let loading = objects.iter().any(|(object, children, scene, animated)| {
        matches!(object.0, ObjectKind::Model { .. })
            // A model's meshes are its children, spawned once it's loaded.
            && children.is_none_or(|c| c.is_empty())
            && !scene.is_some_and(|s| failed(s.0.id().untyped()))
            && !animated.is_some_and(|a| failed(a.gltf.id().untyped()))
    });
    ready.waited += time.delta_secs();
    if !loading || ready.waited > MAX_LOADING_SECONDS {
        if loading {
            warn!("Some models are still loading; playing without them");
        }
        ready.loaded = true;
        ready.steps = 0;
    }
}

#[allow(clippy::type_complexity)]
fn build_colliders(
    mut commands: Commands,
    mut ready: ResMut<CollisionReady>,
    meshes: Res<Assets<Mesh>>,
    new: Query<
        (Entity, &Mesh3d, &GlobalTransform),
        (Without<ColliderBuilt>, Without<SkinnedMesh>, Without<BlobShadowDecal>),
    >,
    parents: Query<&ChildOf>,
    level_objects: Query<(), With<LevelObject>>,
    players: Query<(), With<Character>>,
    props: Query<Option<&PropState>, With<PhysicsProp>>,
) {
    for (source, mesh, global) in &new {
        let root = parents.root_ancestor(source);
        let prop = props.get(root);
        if prop == Ok(None) {
            continue; // `build_props` hasn't decided yet
        }
        if !level_objects.contains(root)
            || players.contains(root)
            || prop == Ok(Some(&PropState::Simulated))
        {
            commands.entity(source).insert(ColliderBuilt);
            continue;
        }
        // Still loading: try again next frame.
        let Some(mesh) = meshes.get(&mesh.0) else {
            continue;
        };
        commands.entity(source).insert(ColliderBuilt);
        // Without this flag, sliding props trip over the seams between triangles.
        let flags = TrimeshFlags::FIX_INTERNAL_EDGES;
        let Some(collider) = Collider::trimesh_from_mesh_with_config(mesh, flags) else {
            warn!("No collision for {source}: its mesh isn't a triangle list");
            continue;
        };
        commands.spawn((
            WorldCollider { source },
            ColliderOwner(source),
            RigidBody::Static,
            collider,
            global.compute_transform(),
        ));
        ready.steps = 0;
    }
}

/// Moves colliders with their meshes and drops those whose mesh is gone.
fn follow_sources(
    mut commands: Commands,
    mut colliders: Query<(Entity, &WorldCollider, &mut Transform)>,
    sources: Query<Ref<GlobalTransform>, With<Mesh3d>>,
) {
    for (entity, collider, mut transform) in &mut colliders {
        match sources.get(collider.source) {
            Ok(global) if global.is_changed() => *transform = global.compute_transform(),
            Ok(_) => {}
            Err(_) => commands.entity(entity).despawn(),
        }
    }
}

/// Starts simulating props once their meshes are loaded.
#[allow(clippy::type_complexity)]
fn build_props(
    mut commands: Commands,
    ready: Res<CollisionReady>,
    meshes: Res<Assets<Mesh>>,
    new: Query<
        (Entity, &PhysicsProp, &LevelObject, &Transform, &GlobalTransform),
        (Without<PropState>, Without<ChildOf>),
    >,
    parts: Query<(&Mesh3d, &GlobalTransform)>,
    children: Query<&Children>,
) {
    // Nothing may fall before there is something to land on.
    if !ready.loaded {
        return;
    }
    for (source, prop, object, start, global) in &new {
        // The body has no scale; it's applied to the collider's points.
        let (scale, rotation, translation) = global.to_scale_rotation_translation();
        let body = Transform::from_translation(translation).with_rotation(rotation);
        let to_body = body.compute_matrix().inverse();

        let parts: Vec<_> = std::iter::once(source)
            .chain(children.iter_descendants(source))
            .filter_map(|e| parts.get(e).ok())
            .collect();
        // Still loading: try again next frame.
        if parts.is_empty() || parts.iter().any(|(mesh, _)| meshes.get(&mesh.0).is_none()) {
            continue;
        }

        // Round shapes exactly (a many-sided hull wobbles and falls over);
        // the convex hull of each mesh for everything else.
        let same = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let (round, uniform) = (same(scale.x, scale.z), same(scale.x, scale.y));
        let exact = match object.0 {
            ObjectKind::Primitive { ref shape, .. } => match *shape {
                Shape::Sphere { radius } if round && uniform => {
                    Some(Collider::sphere(radius * scale.x.abs()))
                }
                Shape::Capsule { radius, length } if round && uniform => {
                    Some(Collider::capsule(radius * scale.x.abs(), length * scale.y.abs()))
                }
                Shape::Cylinder { radius, height } if round => {
                    Some(Collider::cylinder(radius * scale.x.abs(), height * scale.y.abs()))
                }
                _ => None,
            },
            _ => None,
        };
        let collider = exact.or_else(|| {
            let hulls: Vec<_> = parts
                .iter()
                .filter_map(|(mesh, part)| {
                    let to_body = to_body * part.compute_matrix();
                    let Some(VertexAttributeValues::Float32x3(points)) =
                        meshes.get(&mesh.0)?.attribute(Mesh::ATTRIBUTE_POSITION)
                    else {
                        return None;
                    };
                    let points = points
                        .iter()
                        .map(|p| to_body.transform_point3(Vec3::from_array(*p)))
                        .collect();
                    Collider::convex_hull(points)
                })
                .map(|hull| (Position::default(), Rotation::default(), hull))
                .collect();
            (!hulls.is_empty()).then(|| Collider::compound(hulls))
        });
        let volume = collider.as_ref().map_or(0.0, |c| c.mass(1.0));
        let Some(collider) = collider.filter(|_| volume > 0.0) else {
            warn!("No physics for {source}: its meshes have no volume, so it stays fixed");
            commands.entity(source).insert(PropState::Solid);
            continue;
        };
        commands.entity(source).insert(PropState::Simulated);
        commands.spawn((
            PropBody {
                source,
                start: *start,
            },
            ColliderOwner(source),
            RigidBody::Dynamic,
            collider,
            ColliderDensity(prop.mass.max(0.01) / volume),
            ExternalImpulse::default().with_persistence(false),
            TransformInterpolation,
            body,
        ));
    }
}

/// Copies the simulated movement to the visible objects.
fn move_props(
    mut commands: Commands,
    mut bodies: Query<
        (Entity, &PropBody, &mut Transform, &mut LinearVelocity, &mut AngularVelocity),
    >,
    mut sources: Query<&mut Transform, Without<PropBody>>,
) {
    for (entity, prop, mut body, mut linear, mut angular) in &mut bodies {
        let Ok(mut source) = sources.get_mut(prop.source) else {
            commands.entity(entity).despawn();
            continue;
        };
        if body.translation.y < prop.start.translation.y - FALL_LIMIT {
            *body = prop.start.with_scale(Vec3::ONE);
            *linear = LinearVelocity::ZERO;
            *angular = AngularVelocity::ZERO;
        }
        let moved = body.with_scale(source.scale);
        source.set_if_neq(moved);
    }
}
