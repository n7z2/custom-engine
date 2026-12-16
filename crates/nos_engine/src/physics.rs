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
    AngularDamping, AngularVelocity, CoefficientCombine, Collider, ColliderDensity, ColliderDisabled, ComputeMassProperties3d,
    ExternalImpulse, Friction, GravityScale, LinearDamping, LinearVelocity, LockedAxes, Physics,
    PhysicsPlugins, PhysicsTime, Position, Restitution, RigidBody, Rotation, SweptCcd,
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
    level::{LevelObject, NoCollision, ObjectKind, Shape},
    shadows::Effect,
    sound::{self, SoundPlace, SoundSource},
    EngineMode,
};

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            .init_resource::<CollisionReady>()
            .init_resource::<NotSimulatingWarned>()
            .add_systems(OnEnter(EngineMode::Playing), start_physics)
            .add_systems(OnExit(EngineMode::Playing), stop_physics.in_set(StopSet::Cleanup))
            .add_systems(FixedLast, count_physics_steps)
            .add_systems(
                PostUpdate,
                (
                    (move_props, play_hits, end_waiting).before(TransformSystem::TransformPropagate),
                    (follow_sources, check_loaded, build_props, build_colliders, apply_not_solid)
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

/// Taken out of collision by game code (`physics.set_collision_enabled(e, false)`), until play
/// stops. On the object's root; all its colliders are turned off.
#[derive(Component, Clone, Copy, Debug)]
pub struct NotSolid;

/// Falling this far below its start puts an object (or the player) back there.
pub const FALL_LIMIT: f32 = 50.0;

/// Makes a level object move physically while playing: it falls, tumbles and
/// can be pushed. Goes on the object's root.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhysicsProp {
    /// Kilograms.
    pub mass: f32,
    /// 1 is normal, 0 floats, less than 0 rises.
    pub gravity: f32,
    /// 0 is ice, 1 is rubber.
    pub friction: f32,
    /// 0 stays down, 1 bounces back as high as it fell.
    pub bounciness: f32,
    /// How fast moving and spinning slow down by themselves.
    pub drag: f32,
    pub spin_drag: f32,
    /// Directions (of the world) it can't move along or turn around.
    pub lock_move: [bool; 3],
    pub lock_turn: [bool; 3],
    /// Hangs still until something touches it.
    pub waits: bool,
    /// Metres per second when it starts.
    pub start_speed: [f32; 3],
    /// Never goes through thin things, however fast. Costs more.
    pub precise: bool,
    /// Sound file or folder for when it hits something; empty is silent.
    pub hit_sound: String,
}

impl Default for PhysicsProp {
    fn default() -> Self {
        Self {
            mass: 30.0,
            gravity: 1.0,
            friction: 0.5,
            bounciness: 0.0,
            drag: 0.0,
            spin_drag: 0.0,
            lock_move: [false; 3],
            lock_turn: [false; 3],
            waits: false,
            start_speed: [0.0; 3],
            precise: false,
            hit_sound: String::new(),
        }
    }
}

impl PhysicsProp {
    fn locked_axes(&self) -> LockedAxes {
        let mut axes = LockedAxes::new();
        let ([x, y, z], [rx, ry, rz]) = (self.lock_move, self.lock_turn);
        for (locked, lock) in [
            (x, LockedAxes::lock_translation_x as fn(LockedAxes) -> LockedAxes),
            (y, LockedAxes::lock_translation_y),
            (z, LockedAxes::lock_translation_z),
            (rx, LockedAxes::lock_rotation_x),
            (ry, LockedAxes::lock_rotation_y),
            (rz, LockedAxes::lock_rotation_z),
        ] {
            if locked {
                axes = lock(axes);
            }
        }
        axes
    }
}

/// A body with [`PhysicsProp::waits`] that nothing has touched yet.
#[derive(Component)]
struct Waiting {
    gravity: f32,
    start_speed: Vec3,
}

fn end_waiting(
    mut commands: Commands,
    mut bodies: Query<(Entity, &Waiting, &mut LinearVelocity, &mut GravityScale)>,
) {
    for (entity, waiting, mut speed, mut gravity) in &mut bodies {
        if speed.length() > 0.05 {
            gravity.0 = waiting.gravity;
            speed.0 += waiting.start_speed;
            commands.entity(entity).remove::<Waiting>();
        }
    }
}

/// How hard something has to hit to be heard, in metres per second.
const HIT_SPEED: f32 = 1.2;

/// Hears when a body suddenly moves differently.
#[derive(Component)]
struct HitSound {
    sound: String,
    speed: Vec3,
    /// Seconds until it can sound again: it rattles when it lands.
    wait: f32,
}

fn play_hits(
    mut commands: Commands,
    time: Res<Time>,
    mut bodies: Query<(&mut HitSound, &LinearVelocity, &Transform)>,
) {
    for (mut hit, speed, at) in &mut bodies {
        let change = (speed.0 - hit.speed).length();
        hit.speed = speed.0;
        hit.wait -= time.delta_secs();
        if change < HIT_SPEED || hit.wait > 0.0 {
            continue;
        }
        hit.wait = 0.15;
        let volume = (change / 6.0).clamp(0.15, 1.0);
        let sound = SoundSource { volume, vary_pitch: 0.1, ..SoundSource::once(hit.sound.clone()) };
        let at = at.translation;
        commands.queue(move |world: &mut World| {
            sound::play(world, sound, SoundPlace::At(at));
        });
    }
}

/// The simulated body of a [`PhysicsProp`], a separate entity.
#[derive(Component, Clone, Copy, Debug)]
pub struct PropBody {
    pub source: Entity,
    /// Where the object was when play started.
    pub start: Transform,
}

/// Impulses and velocities game code gave a [`PhysicsProp`] object before its
/// body was made (its meshes still loading, or it was spawned this frame):
/// given to the body as it starts. Forces given then are lost, as they only
/// last a frame.
#[derive(Component, Default, Debug)]
pub(crate) struct EarlyPushes {
    /// Newton-seconds, each at a point of the world or at the middle.
    pub impulses: Vec<(Vec3, Option<Vec3>)>,
    /// Metres per second, added to its speed.
    pub speed_change: Vec3,
    /// Its speed instead of `start_speed`.
    pub velocity: Option<Vec3>,
}

/// The objects game code was warned about pushing this play, though they don't
/// simulate physics: each once, so a force given every frame doesn't fill the log.
#[derive(Resource, Default)]
pub(crate) struct NotSimulatingWarned(pub std::collections::HashSet<Entity>);

/// On meshes that need no more attention: they got a collider, or never will.
#[derive(Component)]
struct ColliderBuilt;

/// On [`PhysicsProp`] objects once their meshes are loaded.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PropState {
    /// Moved by its [`PropBody`], this entity.
    Simulated(Entity),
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

fn start_physics(
    mut time: ResMut<Time<Physics>>,
    mut ready: ResMut<CollisionReady>,
    mut warned: ResMut<NotSimulatingWarned>,
) {
    time.unpause();
    *ready = CollisionReady::default();
    warned.0.clear();
}

fn stop_physics(
    mut commands: Commands,
    mut time: ResMut<Time<Physics>>,
    colliders: Query<Entity, Or<(With<WorldCollider>, With<PropBody>)>>,
    props: Query<&PropBody>,
    mut transforms: Query<&mut Transform>,
    built: Query<Entity, Or<(With<ColliderBuilt>, With<PropState>, With<EarlyPushes>)>>,
    not_solid: Query<Entity, With<NotSolid>>,
) {
    time.pause();
    for e in &not_solid {
        commands.entity(e).remove::<NotSolid>();
    }
    for prop in &props {
        if let Ok(mut transform) = transforms.get_mut(prop.source) {
            *transform = prop.start;
        }
    }
    for e in &colliders {
        commands.entity(e).despawn();
    }
    for e in &built {
        commands.entity(e).remove::<(ColliderBuilt, PropState, EarlyPushes)>();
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
        (Without<ColliderBuilt>, Without<SkinnedMesh>, Without<Effect>),
    >,
    parents: Query<&ChildOf>,
    level_objects: Query<(), With<LevelObject>>,
    players: Query<(), With<Character>>,
    props: Query<Option<&PropState>, With<PhysicsProp>>,
    no_collision: Query<(), With<NoCollision>>,
) {
    for (source, mesh, global) in &new {
        let root = parents.root_ancestor(source);
        let prop = props.get(root);
        if prop == Ok(None) {
            continue; // `build_props` hasn't decided yet
        }
        if !level_objects.contains(root)
            || players.contains(root)
            || matches!(prop, Ok(Some(PropState::Simulated(_))))
            || no_collision.contains(root)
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

/// Turns colliders off while their object is [`NotSolid`], and on again after.
#[allow(clippy::type_complexity)]
fn apply_not_solid(
    mut commands: Commands,
    added: Query<(), Added<NotSolid>>,
    mut removed: RemovedComponents<NotSolid>,
    new: Query<(), Added<ColliderOwner>>,
    colliders: Query<(Entity, &ColliderOwner, Has<ColliderDisabled>)>,
    parents: Query<&ChildOf>,
    objects: Query<(), With<LevelObject>>,
    not_solid: Query<(), With<NotSolid>>,
) {
    let was_removed = removed.read().count() > 0;
    if added.is_empty() && !was_removed && new.is_empty() {
        return;
    }
    for (collider, owner, disabled) in &colliders {
        let object = object_of(owner.0, |e| parents.get(e).ok().map(ChildOf::parent), |e| objects.contains(e));
        let off = not_solid.contains(object);
        match (off, disabled) {
            (true, false) => {
                commands.entity(collider).insert(ColliderDisabled);
            }
            (false, true) => {
                commands.entity(collider).remove::<ColliderDisabled>();
            }
            _ => {}
        }
    }
}

/// The level object a mesh or collider owner is part of: the nearest one going
/// up, so an object attached to another is still itself. Its root if there's none.
pub(crate) fn object_of(
    mut entity: Entity,
    parent: impl Fn(Entity) -> Option<Entity>,
    is_object: impl Fn(Entity) -> bool,
) -> Entity {
    loop {
        if is_object(entity) {
            return entity;
        }
        match parent(entity) {
            Some(up) => entity = up,
            None => return entity,
        }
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
        (Entity, &PhysicsProp, &LevelObject, &Transform, &GlobalTransform, Option<&EarlyPushes>),
        (Without<PropState>, Without<ChildOf>),
    >,
    parts: Query<(&Mesh3d, &GlobalTransform)>,
    children: Query<&Children>,
) {
    // Nothing may fall before there is something to land on.
    if !ready.loaded {
        return;
    }
    for (source, prop, object, start, global, early) in &new {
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
            commands.entity(source).insert(PropState::Solid).remove::<EarlyPushes>();
            continue;
        };
        let collider_center = collider.center_of_mass();
        let mut spawned = commands.spawn((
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
            (
                GravityScale(prop.gravity),
                // The floor has ordinary values; the object's own should count most.
                Friction::new(prop.friction.max(0.0)).with_combine_rule(CoefficientCombine::GeometricMean),
                Restitution::new(prop.bounciness.clamp(0.0, 1.0)).with_combine_rule(CoefficientCombine::Max),
                LinearDamping(prop.drag.max(0.0)),
                AngularDamping(prop.spin_drag.max(0.0)),
                LinearVelocity(prop.start_speed.into()),
                prop.locked_axes(),
            ),
        ));
        // Given a push before it started, something moved it already.
        if prop.waits && early.is_none() {
            // Weightless, until something moves it.
            let waiting = Waiting { gravity: prop.gravity, start_speed: prop.start_speed.into() };
            spawned.insert((waiting, GravityScale(0.0), LinearVelocity::ZERO));
        }
        if prop.precise {
            spawned.insert(SweptCcd::default());
        }
        if !prop.hit_sound.is_empty() {
            let speed = Vec3::from(prop.start_speed);
            spawned.insert(HitSound { sound: prop.hit_sound.clone(), speed, wait: 0.0 });
        }
        if let Some(early) = early {
            // Given before it started: its speed from now, then the pushes.
            let mut speed = early.velocity.unwrap_or(prop.start_speed.into()) + early.speed_change;
            for (axis, locked) in prop.lock_move.iter().enumerate() {
                if *locked {
                    speed[axis] = 0.0;
                }
            }
            let center = body.transform_point(collider_center);
            let mut impulse = ExternalImpulse::default().with_persistence(false);
            for (push, at) in &early.impulses {
                impulse.apply_impulse_at_point(*push, at.unwrap_or(center), center);
            }
            spawned.insert((LinearVelocity(speed), impulse));
        }
        let body = spawned.id();
        commands.entity(source).insert(PropState::Simulated(body)).remove::<EarlyPushes>();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{spawn_object, LevelObjectData},
        testing::{floor, run, solid, stop, test_app},
    };

    fn ball(x: f32, y: f32, prop: PhysicsProp) -> LevelObjectData {
        let mut ball = solid(Shape::Sphere { radius: 0.25 }, Transform::from_xyz(x, y, 0.0));
        ball.physics = Some(prop);
        ball
    }

    fn place(app: &App, id: Entity) -> Vec3 {
        app.world().get::<Transform>(id).unwrap().translation
    }

    #[test]
    fn settings_of_physics_objects() {
        let mut app = test_app(60.0);
        spawn_object(app.world_mut(), &floor());
        let mut add = |x: f32, y: f32, prop| spawn_object(app.world_mut(), &ball(x, y, prop));
        let normal = add(0.0, 2.0, default());
        let floats = add(2.0, 2.0, PhysicsProp { gravity: 0.0, ..default() });
        let bounces = add(4.0, 2.0, PhysicsProp { bounciness: 0.9, ..default() });
        let held = add(6.0, 2.0, PhysicsProp { lock_move: [false, true, false], ..default() });
        let thrown = add(8.0, 2.0, PhysicsProp { start_speed: [0.0, 0.0, 3.0], gravity: 0.0, ..default() });
        let waits = add(10.0, 2.0, PhysicsProp { waits: true, ..default() });
        let hit = add(12.0, 2.0, PhysicsProp { waits: true, ..default() });
        add(12.0, 5.0, PhysicsProp { gravity: 1.0, ..default() });

        let mut highest: f32 = 0.0;
        for frame in 0..180 {
            app.update();
            if frame > 50 {
                highest = highest.max(place(&app, bounces).y);
            }
        }
        assert!((place(&app, normal).y - 0.25).abs() < 0.05);
        assert!((place(&app, floats).y - 2.0).abs() < 0.01);
        assert!(highest > 1.2, "{highest}");
        assert!((place(&app, held).y - 2.0).abs() < 0.01);
        assert!(place(&app, thrown).z > 4.0);
        assert!((place(&app, waits).y - 2.0).abs() < 0.01, "nothing touched it");
        assert!(place(&app, hit).y < 1.0, "something fell on it");

        // Stop puts everything back.
        stop(&mut app);
        assert_eq!(place(&app, normal), Vec3::new(0.0, 2.0, 0.0));
    }

    #[test]
    fn falls_through_what_is_not_solid() {
        let mut app = test_app(60.0);
        spawn_object(app.world_mut(), &floor());
        let shelf = |x: f32| solid(Shape::Cuboid { size: [1.0, 0.1, 1.0] }, Transform::from_xyz(x, 1.0, 0.0));
        spawn_object(app.world_mut(), &shelf(0.0));
        spawn_object(app.world_mut(), &LevelObjectData { no_collision: true, ..shelf(3.0) });
        let [on, through] = [0.0, 3.0].map(|x| spawn_object(app.world_mut(), &ball(x, 2.0, default())));
        run(&mut app, 2.0);
        assert!(place(&app, on).y > 1.2);
        assert!(place(&app, through).y < 0.3);
    }

    #[test]
    fn hits_are_heard_once() {
        let mut app = test_app(60.0);
        spawn_object(app.world_mut(), &floor());
        let sound = PhysicsProp { hit_sound: "tone.wav".into(), ..default() };
        spawn_object(app.world_mut(), &ball(0.0, 2.0, sound));
        let mut hits = 0;
        for _ in 0..120 {
            app.update();
            let mut bodies = app.world_mut().query::<&HitSound>();
            hits += bodies.iter(app.world()).filter(|h| h.wait == 0.15).count();
        }
        assert_eq!(hits, 1);
    }

    #[test]
    fn old_levels_only_have_a_mass() {
        let prop: PhysicsProp = ron::from_str("(mass: 12.0)").unwrap();
        assert_eq!(prop, PhysicsProp { mass: 12.0, ..default() });
    }
}
