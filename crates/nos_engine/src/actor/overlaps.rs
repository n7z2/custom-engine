//! What is in each collision volume while playing, and the events that say so:
//! `on_overlap_begin` / `on_overlap_end` (Unreal's `NotifyActorBeginOverlap` /
//! `NotifyActorEndOverlap`), `physics.overlapping` (`GetOverlappingActors`) and
//! volumes set from code. The volumes themselves are in [`crate::volume`].
//! Guide: `docs/manual/ActorContext.md`, "physics".

use avian3d::prelude::{SpatialQueryFilter, SpatialQueryPipeline};
use bevy::{ecs::entity_disabling::Disabled, prelude::*};

use super::{
    call_actor,
    group::PhysicsGroup,
    looking::{root_of, world_transform},
    ActorData, BeforePlay, Begun, Call, PlaySet, StopSet,
};
use crate::{
    bake::StaticGeometry,
    character::Pawn,
    level::{tag_matches, Tags},
    physics::{CollisionReady, PhysicsProp},
    project::{ProjectCollision, ProjectSettings},
    volume::{CollisionKind, CollisionVolume, TriggerFilter},
    EngineMode,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(Update, update_overlaps.in_set(PlaySet::Overlaps))
        .add_systems(OnExit(EngineMode::Playing), forget_overlaps.in_set(StopSet::Cleanup));
}

/// What is in an object's volume, in the order it came in; as the last
/// `on_overlap_begin` / `on_overlap_end` said.
#[derive(Component, Clone, Debug, Default)]
struct Overlaps(Vec<Entity>);

/// The volume was set by game code; gone when play stops (level objects get
/// their own back from the level).
#[derive(Component)]
struct VolumeSetInPlay;

/// The objects in a volume now: solid ones that aren't its own object, removed
/// or Static (the level's walls and floors: Unreal's static meshes have Generate
/// Overlap Events off), of a kind its `filter` lets in, and with its `only_tag`.
/// Turning overlap events on and off per object, and kinds of a game's own,
/// come with the roadmap's collision presets item.
fn inside(world: &World, owner: Entity, volume: &CollisionVolume, filter: &TriggerFilter) -> Vec<Entity> {
    let Some(pipeline) = world.get_resource::<SpatialQueryPipeline>() else { return Vec::new() };
    let placed = volume.placed(&world_transform(world, owner));
    let query = SpatialQueryFilter::default();
    let mut found: Vec<Entity> = Vec::new();
    for collider in pipeline.shape_intersections(&placed.collider(), placed.center, placed.rotation, &query) {
        let object = root_of(world, collider);
        let left_out = world.get::<Disabled>(object).is_some() || world.get::<StaticGeometry>(object).is_some();
        if object == owner || found.contains(&object) || left_out {
            continue;
        }
        if !filter.counts(kind_of(world, object)) {
            continue;
        }
        let tagged = |tags: &Tags| tags.0.iter().any(|tag| tag_matches(tag, &volume.only_tag));
        if !volume.only_tag.is_empty() && !world.get::<Tags>(object).is_some_and(tagged) {
            continue;
        }
        found.push(object);
    }
    found
}

/// What kind of object `object` (not Static) is, for a trigger filter: a
/// character, one with Simulate Physics on, or another movable one.
fn kind_of(world: &World, object: Entity) -> CollisionKind {
    if world.get::<Pawn>(object).is_some() {
        CollisionKind::Character
    } else if world.get::<PhysicsProp>(object).is_some() {
        CollisionKind::PhysicsObject
    } else {
        CollisionKind::Movable
    }
}

/// The filter a volume's Triggered By names, from the project's; Anything for a
/// name there's none of, said in the log once per name (`unknown`).
fn filter_of(world: &World, volume: &CollisionVolume, unknown: &mut Vec<String>) -> TriggerFilter {
    let found = match world.get_resource::<ProjectSettings>() {
        Some(project) => project.collision.trigger_filter(&volume.triggered_by),
        None => ProjectCollision::default().trigger_filter(&volume.triggered_by),
    };
    found.unwrap_or_else(|| {
        let name = volume.triggered_by.trim().to_owned();
        if !unknown.contains(&name) {
            warn!("No trigger filter called \"{name}\" (Project Settings > Collision): its volumes count anything");
            unknown.push(name);
        }
        TriggerFilter::built_in()[0].clone()
    })
}

/// Works out what is in every volume and tells the classes what came in and
/// went out. Once the level can be collided with, and for a class only after
/// its `on_begin`.
fn update_overlaps(
    world: &mut World,
    mut unknown_filters: Local<Vec<String>>,
    taken_away: &mut QueryState<(Entity, &Overlaps), Without<CollisionVolume>>,
    removed: &mut QueryState<Entity, (With<Overlaps>, With<Disabled>)>,
    volumes: &mut QueryState<(Entity, &CollisionVolume)>,
) {
    // A volume taken away: everything in it leaves.
    let gone: Vec<(Entity, Vec<Entity>)> = taken_away.iter(world).map(|(e, o)| (e, o.0.clone())).collect();
    for (e, left) in gone {
        world.entity_mut(e).remove::<Overlaps>();
        for other in left {
            call_actor(world, e, Call::OverlapEnd(other));
        }
    }
    // Its object removed: nothing more to tell it.
    let removed: Vec<Entity> = removed.iter(world).collect();
    for e in removed {
        world.entity_mut(e).remove::<Overlaps>();
    }
    if !world.resource::<CollisionReady>().is_ready() {
        return;
    }
    let volumes: Vec<(Entity, CollisionVolume)> = volumes.iter(world).map(|(e, v)| (e, v.clone())).collect();
    for (e, volume) in volumes {
        let Ok(entity) = world.get_entity(e) else { continue };
        // Removed by an earlier event this frame, or its class hasn't begun.
        if entity.contains::<Disabled>() || (entity.contains::<ActorData>() && !entity.contains::<Begun>()) {
            continue;
        }
        let filter = filter_of(world, &volume, &mut unknown_filters);
        let now = inside(world, e, &volume, &filter);
        let before = world.get::<Overlaps>(e).map(|o| o.0.clone()).unwrap_or_default();
        let left: Vec<Entity> = before.iter().copied().filter(|o| !now.contains(o)).collect();
        let came: Vec<Entity> = now.iter().copied().filter(|o| !before.contains(o)).collect();
        if left.is_empty() && came.is_empty() && world.get::<Overlaps>(e).is_some() {
            continue;
        }
        world.entity_mut(e).insert(Overlaps(before));
        // One at a time, as Unreal: each is in the list (or out of it) by its
        // event. Until an event takes the volume or its object away.
        for other in left {
            if !active(world, e) {
                break;
            }
            if let Some(mut overlaps) = world.get_mut::<Overlaps>(e) {
                overlaps.0.retain(|x| *x != other);
            }
            call_actor(world, e, Call::OverlapEnd(other));
        }
        for other in came {
            if !active(world, e) {
                break;
            }
            // Removed by an earlier event this frame: it never came in.
            if world.get_entity(other).map_or(true, |o| o.contains::<Disabled>()) {
                continue;
            }
            if let Some(mut overlaps) = world.get_mut::<Overlaps>(e) {
                overlaps.0.push(other);
            }
            call_actor(world, e, Call::OverlapBegin(other));
        }
    }
}

/// It's there and still has its volume.
fn active(world: &World, e: Entity) -> bool {
    world.get_entity(e).is_ok_and(|e| !e.contains::<Disabled>() && e.contains::<CollisionVolume>())
}

/// On Stop: nothing is in any volume, and volumes set by code go.
fn forget_overlaps(
    mut commands: Commands,
    // Removed objects are back by now (`StopSet::Revive`).
    overlaps: Query<Entity, With<Overlaps>>,
    set_in_play: Query<(Entity, Has<BeforePlay>), With<VolumeSetInPlay>>,
) {
    for e in &overlaps {
        commands.entity(e).remove::<Overlaps>();
    }
    for (e, level_object) in &set_in_play {
        // A level object's own comes back with the rest of it (`restore_level`).
        if level_object {
            commands.entity(e).remove::<VolumeSetInPlay>();
        } else {
            commands.entity(e).remove::<(VolumeSetInPlay, CollisionVolume)>();
        }
    }
}

impl PhysicsGroup<'_, '_> {
    /// Gives an object a collision volume, or changes the one it has, until play
    /// stops: a box, sphere or capsule that blocks nothing and tells its class
    /// what comes in and goes out (`on_overlap_begin` / `on_overlap_end`) from
    /// the next frame. One per object; it moves, turns and sizes with it.
    /// Unreal: adding a `UBoxComponent` (`USphereComponent`, `UCapsuleComponent`)
    /// with `SetBoxExtent` and a collision preset.
    pub fn set_volume(self, of: Entity, volume: CollisionVolume) {
        let Ok(mut object) = self.ctx.ecs.get_entity_mut(of) else { return };
        if object.get::<CollisionVolume>() != Some(&volume) {
            object.insert(volume);
        }
        object.insert(VolumeSetInPlay);
    }

    /// Takes an object's volume away until play stops: what was in it gets
    /// `on_overlap_end` next frame. Unreal: `UActorComponent::DestroyComponent`.
    pub fn remove_volume(self, of: Entity) {
        if let Ok(mut object) = self.ctx.ecs.get_entity_mut(of) {
            object.remove::<CollisionVolume>();
        }
    }

    /// What is in this actor's volume, in the order it came in: the same
    /// objects `on_overlap_begin` told it about and `on_overlap_end` not yet.
    /// Empty without a volume. Unreal: `AActor::GetOverlappingActors`.
    pub fn overlapping(self) -> Vec<Entity> {
        let me = self.ctx.entity;
        self.overlapping_of(me)
    }

    /// What is in another object's volume. Unreal: `GetOverlappingActors` on
    /// that actor.
    pub fn overlapping_of(self, of: Entity) -> Vec<Entity> {
        let world = &*self.ctx.ecs;
        let Ok(object) = world.get_entity(of) else { return Vec::new() };
        if object.contains::<Disabled>() || !object.contains::<CollisionVolume>() {
            return Vec::new();
        }
        let there = |e: &&Entity| world.get_entity(**e).is_ok_and(|e| !e.contains::<Disabled>());
        object.get::<Overlaps>().map(|o| o.0.iter().filter(there).copied().collect()).unwrap_or_default()
    }

    /// `other` is in this actor's volume. Unreal: `AActor::IsOverlappingActor`.
    pub fn is_overlapping(self, other: Entity) -> bool {
        self.overlapping().contains(&other)
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::{
        actor::{Actor, ActorAppExt, ActorContext, ClassFields},
        level::{spawn_object, LevelObjectData, ObjectKind, Shape},
        testing::{floor, run, solid, stop, test_app_with},
    };

    /// Writes down what its volume tells it: "+Crate", "-Crate".
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    struct Gate {
        #[serde(skip)]
        seen: Vec<String>,
    }

    impl Actor for Gate {
        const TICKS: bool = false;
        fn on_overlap_begin(&mut self, ctx: &mut ActorContext, other: Entity) {
            self.seen.push(format!("+{}", ctx.get::<Name>(other).map_or("?", |n| n.as_str())));
        }
        fn on_overlap_end(&mut self, ctx: &mut ActorContext, other: Entity) {
            self.seen.push(format!("-{}", ctx.get::<Name>(other).map_or("?", |n| n.as_str())));
        }
    }

    fn crate_at(name: &str, at: Vec3) -> LevelObjectData {
        let mut data = solid(Shape::Cuboid { size: [0.5; 3] }, Transform::from_translation(at));
        data.name = name.into();
        data
    }

    fn only_characters(volume: CollisionVolume) -> CollisionVolume {
        CollisionVolume { triggered_by: TriggerFilter::ONLY_CHARACTERS.into(), ..volume }
    }

    fn gate(name: &str, at: Vec3, volume: CollisionVolume) -> LevelObjectData {
        LevelObjectData::new(name, Transform::from_translation(at), ObjectKind::Empty)
            .with_actor(crate::actor::ActorData::new("Gate"))
            .with_volume(volume)
    }

    fn seen(app: &App, gate: Entity) -> Vec<String> {
        app.world().get::<Gate>(gate).map(|g| g.seen.clone()).unwrap_or_default()
    }

    fn ctx(app: &mut App, me: Entity) -> ActorContext<'_> {
        ActorContext { ecs: app.world_mut(), entity: me }
    }

    fn put(app: &mut App, e: Entity, at: Vec3) {
        app.world_mut().get_mut::<Transform>(e).unwrap().translation = at;
    }

    #[test]
    fn volumes_tell_their_class_what_comes_and_goes() {
        let mut app = test_app_with(60.0, |app: &mut App| {
            app.add_actor::<Gate>();
        });
        spawn_object(app.world_mut(), &floor());
        let gate = spawn_object(app.world_mut(), &gate("Gate", Vec3::new(0.0, 1.5, 0.0), CollisionVolume::cuboid(Vec3::ONE)));
        let crate_ = spawn_object(app.world_mut(), &crate_at("Crate", Vec3::new(5.0, 1.5, 0.0)));
        run(&mut app, 0.5);
        assert!(seen(&app, gate).is_empty(), "the floor is under it, the crate away: {:?}", seen(&app, gate));

        put(&mut app, crate_, Vec3::new(0.5, 1.5, 0.0));
        run(&mut app, 0.2);
        assert_eq!(seen(&app, gate), ["+Crate"]);
        assert_eq!(ctx(&mut app, gate).physics().overlapping(), [crate_]);
        assert!(ctx(&mut app, gate).physics().is_overlapping(crate_));
        run(&mut app, 0.2);
        assert_eq!(seen(&app, gate), ["+Crate"], "told once");

        put(&mut app, crate_, Vec3::new(5.0, 1.5, 0.0));
        run(&mut app, 0.2);
        assert_eq!(seen(&app, gate), ["+Crate", "-Crate"]);
        assert!(ctx(&mut app, gate).physics().overlapping().is_empty());

        // Removed while in it: it leaves.
        put(&mut app, crate_, Vec3::new(0.0, 1.5, 0.0));
        run(&mut app, 0.2);
        ctx(&mut app, gate).world().despawn(crate_);
        run(&mut app, 0.2);
        assert_eq!(seen(&app, gate), ["+Crate", "-Crate", "+Crate", "-Crate"]);
        assert!(ctx(&mut app, gate).physics().overlapping().is_empty());
    }

    /// Removes every object tagged "Prey" but the first that comes in.
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    struct Hunter {
        #[serde(skip)]
        seen: Vec<String>,
    }

    impl Actor for Hunter {
        const TICKS: bool = false;
        fn on_overlap_begin(&mut self, ctx: &mut ActorContext, other: Entity) {
            self.seen.push(format!("+{}", ctx.get::<Name>(other).map_or("?", |n| n.as_str())));
            for prey in ctx.world().all_with_tag("Prey") {
                if prey != other {
                    ctx.world().despawn(prey);
                }
            }
        }
        fn on_overlap_end(&mut self, ctx: &mut ActorContext, other: Entity) {
            self.seen.push(format!("-{}", ctx.get::<Name>(other).map_or("?", |n| n.as_str())));
        }
    }

    #[test]
    fn objects_removed_by_an_earlier_event_never_come_in() {
        let mut app = test_app_with(60.0, |app: &mut App| {
            app.add_actor::<Hunter>();
        });
        spawn_object(app.world_mut(), &floor());
        let hunter = LevelObjectData::new("Hunter", Transform::from_xyz(0.0, 1.5, 0.0), ObjectKind::Empty)
            .with_actor(crate::actor::ActorData::new("Hunter"))
            .with_volume(CollisionVolume::cuboid(Vec3::ONE));
        let hunter = spawn_object(app.world_mut(), &hunter);
        let prey = |name: &str, x: f32| LevelObjectData { tags: vec!["Prey".into()], ..crate_at(name, Vec3::new(x, 1.5, 5.0)) };
        let a = spawn_object(app.world_mut(), &prey("A", -0.4));
        let b = spawn_object(app.world_mut(), &prey("B", 0.4));
        run(&mut app, 0.5);
        // Both in at once: the first one's event removes the other.
        put(&mut app, a, Vec3::new(-0.4, 1.5, 0.0));
        put(&mut app, b, Vec3::new(0.4, 1.5, 0.0));
        run(&mut app, 0.3);
        let seen = app.world().get::<Hunter>(hunter).unwrap().seen.clone();
        assert!(seen == ["+A"] || seen == ["+B"], "one came in, the removed one never: {seen:?}");
        let inside = ctx(&mut app, hunter).physics().overlapping();
        assert_eq!(inside.len(), 1);
    }

    #[test]
    fn static_walls_and_floors_are_not_in_volumes() {
        let mut app = test_app_with(60.0, |app: &mut App| {
            app.add_actor::<Gate>();
        });
        let mut ground = floor().with_static();
        ground.name = "Floor".into();
        spawn_object(app.world_mut(), &ground);
        let mut wall = solid(Shape::Cuboid { size: [0.2, 3.0, 4.0] }, Transform::from_xyz(1.0, 1.5, 0.0)).with_static();
        wall.name = "Wall".into();
        let wall = spawn_object(app.world_mut(), &wall);
        // OverlapAll, through the floor and into the wall.
        let gate = spawn_object(app.world_mut(), &gate("Gate", Vec3::new(0.0, 1.0, 0.0), CollisionVolume::cuboid(Vec3::new(1.5, 1.5, 1.0))));
        spawn_object(app.world_mut(), &crate_at("Crate", Vec3::new(-0.5, 0.25, 0.0)));
        run(&mut app, 0.5);
        assert_eq!(seen(&app, gate), ["+Crate"], "the crate, not the Static floor and wall");

        // The same wall not Static counts.
        let mut data = crate::level::object_data(app.world().entity(wall)).unwrap();
        data.static_geometry = false;
        crate::level::apply_object(app.world_mut(), wall, &data);
        run(&mut app, 0.3);
        assert_eq!(seen(&app, gate), ["+Crate", "+Wall"]);
    }

    #[test]
    fn volumes_count_pawns_or_tags_only_and_come_from_code() {
        let mut app = test_app_with(60.0, |app: &mut App| {
            app.add_actor::<Gate>();
        });
        spawn_object(app.world_mut(), &floor());
        let pawns = spawn_object(app.world_mut(), &gate("Pawns", Vec3::new(0.0, 1.0, 0.0), only_characters(CollisionVolume::sphere(1.5))));
        let keys = spawn_object(app.world_mut(), &gate("Keys", Vec3::new(0.0, 1.0, 0.0), CollisionVolume { only_tag: "Item".into(), ..CollisionVolume::capsule(1.5, 2.0) }));
        let mut key = crate_at("Key", Vec3::new(0.5, 1.0, 0.0));
        key.tags = vec!["Item.Key.Red".into()];
        let key = spawn_object(app.world_mut(), &key);
        spawn_object(app.world_mut(), &crate_at("Crate", Vec3::new(-0.5, 1.0, 0.0)));
        let player = spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::from_xyz(0.0, 0.0, 0.8), ObjectKind::Player));
        run(&mut app, 0.5);
        assert_eq!(seen(&app, pawns), ["+Player"]);
        assert_eq!(seen(&app, keys), ["+Key"]);

        // From code, on an object without a class, and asked from another.
        let free = spawn_object(app.world_mut(), &crate_at("Free", Vec3::new(10.0, 1.0, 0.0)));
        put(&mut app, key, Vec3::new(10.0, 4.0, 0.5));
        run(&mut app, 0.1); // the level remembers it without a volume
        // Above the floor, which would count too.
        ctx(&mut app, pawns).physics().set_volume(free, CollisionVolume::cuboid(Vec3::splat(2.0)).at(Vec3::Y * 3.0));
        run(&mut app, 0.3);
        assert_eq!(ctx(&mut app, pawns).physics().overlapping_of(free), [key]);
        assert_eq!(seen(&app, keys), ["+Key", "-Key"]);

        // Taken away from a class: what was in it leaves.
        ctx(&mut app, pawns).physics().remove_volume(pawns);
        run(&mut app, 0.1);
        assert_eq!(seen(&app, pawns), ["+Player", "-Player"]);
        assert!(ctx(&mut app, pawns).physics().overlapping_of(player).is_empty(), "no volume");

        // Stop: the level's volumes back as they were, none from code, nothing inside.
        stop(&mut app);
        let world = app.world_mut();
        assert_eq!(world.get::<CollisionVolume>(pawns), Some(&only_characters(CollisionVolume::sphere(1.5))));
        assert!(world.get::<CollisionVolume>(free).is_none());
        assert_eq!(world.query::<&Overlaps>().iter(world).count(), 0);

        // While editing nothing is worked out.
        put(&mut app, free, Vec3::new(0.0, 1.0, 0.0));
        run(&mut app, 0.3);
        let world = app.world_mut();
        assert_eq!(world.query::<&Overlaps>().iter(world).count(), 0);
    }

    #[test]
    fn the_projects_trigger_filters_choose_what_counts() {
        let mut app = test_app_with(60.0, |app: &mut App| {
            app.add_actor::<Gate>();
        });
        let props = TriggerFilter { name: "Props".into(), characters: false, physics_objects: true, movable_objects: false };
        let project = ProjectSettings { collision: ProjectCollision { trigger_filters: vec![props] }, ..default() };
        app.insert_resource(project);
        spawn_object(app.world_mut(), &floor().with_static());
        let filtered = |name: &str| CollisionVolume { triggered_by: name.into(), ..CollisionVolume::cuboid(Vec3::new(2.0, 1.0, 2.0)) };
        let props = spawn_object(app.world_mut(), &gate("Props", Vec3::Y, filtered("Props")));
        let ghosts = spawn_object(app.world_mut(), &gate("Ghosts", Vec3::Y, filtered("Ghosts")));
        spawn_object(app.world_mut(), &crate_at("Box", Vec3::new(-1.0, 0.25, 0.0)).with_physics(5.0));
        spawn_object(app.world_mut(), &crate_at("Shelf", Vec3::new(1.0, 1.0, 0.0)));
        spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::from_xyz(0.0, 0.0, 1.0), ObjectKind::Player));
        run(&mut app, 0.5);
        assert_eq!(seen(&app, props), ["+Box"], "only the physics object");
        let mut everything = seen(&app, ghosts);
        everything.sort();
        assert_eq!(everything, ["+Box", "+Player", "+Shelf"], "no such filter: anything");
    }
}
