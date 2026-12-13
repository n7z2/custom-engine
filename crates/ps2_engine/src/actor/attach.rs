//! Attaching objects to others, and the player's view as something to attach
//! to, like Unreal's `AttachToActor` and the player camera: a thing being
//! carried, a torch in the hand, a lamp on a moving platform (rule 13). Guide:
//! `docs/manual/ActorContext.md`, "transform" and "camera".

use bevy::prelude::*;

use super::{
    group::{CameraGroup, TransformGroup},
    looking::world_transform,
    StopSet,
};
use crate::{player::PlayerCamera, EngineMode};

pub(super) fn build(app: &mut App) {
    app.add_systems(OnExit(EngineMode::Playing), detach_all.in_set(StopSet::Cleanup));
}

/// Attached by game code; let go of when play stops.
#[derive(Component)]
struct AttachedInPlay;

impl CameraGroup<'_, '_> {
    /// The player's view, the camera they see through, as an object to attach
    /// things to: what's attached to it stays in the same place on screen.
    /// Nothing if there's no player camera. Unreal: the player's
    /// `UCameraComponent`, which things attach to.
    pub fn object(self) -> Option<Entity> {
        let world = &mut *self.ctx.ecs;
        let mut views = world.query_filtered::<Entity, With<PlayerCamera>>();
        views.iter(world).next()
    }
}

impl TransformGroup<'_, '_> {
    /// Attaches `child` to `parent`, `offset` from it in the parent's own
    /// directions (−Z ahead, +Y up): from then on it moves and turns with it,
    /// the same frame, until [`TransformGroup::detach`] or play stops. Its
    /// transform is then `offset`, relative to the parent. Nothing if either is
    /// gone or `parent` is attached to `child`. Unreal: `AActor::AttachToActor`.
    pub fn attach(self, child: Entity, parent: Entity, offset: Transform) {
        let world = &mut *self.ctx.ecs;
        if child == parent || world.get_entity(child).is_err() || world.get_entity(parent).is_err() {
            return;
        }
        let mut up = Some(parent);
        while let Some(at) = up {
            if at == child {
                return;
            }
            up = world.get::<ChildOf>(at).map(ChildOf::parent);
        }
        world.entity_mut(child).insert((ChildOf(parent), offset, AttachedInPlay));
    }

    /// Lets go of an attached object where it is now. Nothing if it isn't
    /// attached. Unreal: `AActor::DetachFromActor`.
    pub fn detach(self, child: Entity) {
        let world = &mut *self.ctx.ecs;
        if world.get::<AttachedInPlay>(child).is_none() {
            return;
        }
        let place = world_transform(world, child);
        world.entity_mut(child).remove::<(ChildOf, AttachedInPlay)>().insert(place);
    }
}

/// Before the level is put back as it was.
fn detach_all(mut commands: Commands, attached: Query<Entity, With<AttachedInPlay>>) {
    for entity in &attached {
        commands.entity(entity).remove::<(ChildOf, AttachedInPlay)>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actor::ActorContext,
        level::{spawn_object, LevelObjectData, Shape},
        testing::{run, solid, stop, test_app},
    };

    #[test]
    fn attached_things_follow_and_are_let_go_of() {
        let mut app = test_app(60.0);
        let view = app.world_mut().spawn((Transform::from_xyz(0.0, 1.5, 0.0), PlayerCamera)).id();
        let start = Transform::from_xyz(3.0, 0.5, 0.0);
        let thing = spawn_object(app.world_mut(), &solid(Shape::Cuboid { size: [0.2; 3] }, start));
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        assert_eq!(ctx.camera().object(), Some(view));

        ctx.transform().attach(thing, view, Transform::from_xyz(0.0, -0.2, -0.5));
        ctx.transform().attach(view, thing, Transform::IDENTITY);
        assert!(ctx.get::<ChildOf>(view).is_none(), "not attached to what's attached to it");
        ctx.get_mut::<Transform>(view).unwrap().rotate_y(std::f32::consts::FRAC_PI_2);
        let place = world_transform(ctx.ecs, thing);
        assert!(place.translation.abs_diff_eq(Vec3::new(-0.5, 1.3, 0.0), 0.01), "{place:?}");
        run(&mut app, 0.1);
        let global = app.world().get::<GlobalTransform>(thing).unwrap().translation();
        assert!(global.abs_diff_eq(Vec3::new(-0.5, 1.3, 0.0), 0.01), "drawn there: {global}");

        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        ctx.transform().detach(thing);
        assert!(ctx.get::<ChildOf>(thing).is_none());
        assert!(ctx.get::<Transform>(thing).unwrap().translation.abs_diff_eq(Vec3::new(-0.5, 1.3, 0.0), 0.01));

        ctx.transform().attach(thing, view, Transform::IDENTITY);
        stop(&mut app);
        assert!(app.world().get::<ChildOf>(thing).is_none(), "let go of on Stop");
        assert_eq!(app.world().get::<Transform>(thing), Some(&start), "and back where it was");
    }

    #[test]
    fn bounds_and_what_overlaps_a_box() {
        let mut app = test_app(60.0);
        let table = spawn_object(app.world_mut(), &solid(Shape::Cuboid { size: [2.0, 1.0, 1.0] }, Transform::from_xyz(0.0, 0.5, 0.0)));
        let mut cup = solid(Shape::Cuboid { size: [0.2; 3] }, Transform::from_xyz(0.5, 1.1, 0.0));
        cup.name = "Cup".into();
        let cup = spawn_object(app.world_mut(), &cup);
        let me = spawn_object(app.world_mut(), &LevelObjectData { name: "Me".into(), ..solid(Shape::Cuboid { size: [0.2; 3] }, Transform::from_xyz(-0.5, 1.1, 0.0)) });
        run(&mut app, 0.2);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };

        let bounds = ctx.transform().bounds_of(table).unwrap();
        assert!(bounds.center.abs_diff_eq(Vec3::new(0.0, 0.5, 0.0), 0.001), "{bounds:?}");
        assert!(bounds.half_size.abs_diff_eq(Vec3::new(1.0, 0.5, 0.5), 0.001), "{bounds:?}");

        // On the table, around the cup and this actor: the cup, then the table under it.
        let over = ctx.physics().overlap_box(Vec3::new(0.3, 1.0, 0.0), Vec3::new(0.4, 0.2, 0.2), Quat::IDENTITY, &[]);
        assert_eq!(over, [cup, table]);
        assert_eq!(ctx.physics().overlap_box(Vec3::new(0.3, 1.0, 0.0), Vec3::splat(0.2), Quat::IDENTITY, &[table, cup]), []);
        assert_eq!(ctx.physics().overlap_box(Vec3::new(0.0, 3.0, 0.0), Vec3::splat(0.5), Quat::IDENTITY, &[]), [], "nothing up there");
        ctx.physics().set_collision_enabled(cup, false);
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
        assert_eq!(ctx.physics().overlap_box(Vec3::new(0.5, 1.25, 0.0), Vec3::splat(0.15), Quat::IDENTITY, &[]), [], "not solid");
    }
}
