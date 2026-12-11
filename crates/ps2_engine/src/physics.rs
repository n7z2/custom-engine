//! Level collision, on top of `avian3d`.
//!
//! In Play mode every mesh of a level object gets an exact static collider
//! (a separate, unnamed [`WorldCollider`] entity that follows the mesh), so
//! nothing has to be set up by hand. Leaving Play mode removes them again and
//! pauses the simulation: the editor never pays for physics.
//!
//! The player and skinned meshes are skipped. To query the world use avian's
//! `SpatialQuery`, once [`CollisionReady::is_ready`].

use avian3d::prelude::{Collider, Physics, PhysicsPlugins, PhysicsTime, RigidBody};
use bevy::{prelude::*, render::mesh::skinning::SkinnedMesh, transform::TransformSystem};

use crate::{
    level::LevelObject, player::PlayerController, shadows::BlobShadowDecal, EngineMode,
};

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .init_resource::<CollisionReady>()
            .add_systems(OnEnter(EngineMode::Playing), start_physics)
            .add_systems(OnExit(EngineMode::Playing), stop_physics)
            .add_systems(FixedLast, count_physics_steps)
            .add_systems(
                PostUpdate,
                (follow_sources, build_colliders)
                    .chain()
                    .after(TransformSystem::TransformPropagate)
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

/// On meshes that were already turned into a collider (or can't be).
#[derive(Component)]
struct ColliderBuilt;

/// Physics steps since colliders were last added. New colliders can only be
/// hit after a step, so wait for this before letting things fall.
#[derive(Resource, Default, Debug)]
pub struct CollisionReady {
    /// The level was turned into colliders at least once since Play started.
    built: bool,
    steps: u32,
}

impl CollisionReady {
    pub fn is_ready(&self) -> bool {
        self.built && self.steps >= 2
    }
}

fn start_physics(mut time: ResMut<Time<Physics>>, mut ready: ResMut<CollisionReady>) {
    time.unpause();
    *ready = CollisionReady::default();
}

fn stop_physics(
    mut commands: Commands,
    mut time: ResMut<Time<Physics>>,
    colliders: Query<Entity, With<WorldCollider>>,
    built: Query<Entity, With<ColliderBuilt>>,
) {
    time.pause();
    for e in &colliders {
        commands.entity(e).despawn();
    }
    for e in &built {
        commands.entity(e).remove::<ColliderBuilt>();
    }
}

fn count_physics_steps(mut ready: ResMut<CollisionReady>) {
    ready.steps = ready.steps.saturating_add(1);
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
    players: Query<(), With<PlayerController>>,
) {
    if !ready.built {
        ready.built = true;
        ready.steps = 0;
    }
    for (source, mesh, global) in &new {
        let root = parents.root_ancestor(source);
        if !level_objects.contains(root) || players.contains(root) {
            continue;
        }
        // Still loading: try again next frame.
        let Some(mesh) = meshes.get(&mesh.0) else {
            continue;
        };
        commands.entity(source).insert(ColliderBuilt);
        let Some(collider) = Collider::trimesh_from_mesh(mesh) else {
            warn!("No collision for {source}: its mesh isn't a triangle list");
            continue;
        };
        commands.spawn((
            WorldCollider { source },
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
