//! Attaching objects to others, and the player's view as something to attach
//! to, like Unreal's `AttachToActor` and the player camera: a thing being
//! carried, a torch in the hand, a lamp on a moving platform (rule 13). Guide:
//! `docs/manual/ActorContext.md`, "transform" and "camera".

use bevy::prelude::*;

use super::{
    group::{CameraGroup, TransformGroup},
    looking::world_transform,
    PlaySet, StopSet,
};
use crate::{
    character::{Character, Pawn},
    player::{PlayerCamera, PlayerController, PlayerViewArm},
    EngineMode,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(OnExit(EngineMode::Playing), detach_all.in_set(StopSet::Cleanup))
        // After the player's view is placed for this frame, so what follows it
        // with a lag aims where the view is now, not where it was.
        .add_systems(
            Update,
            follow_with_lag.after(PlaySet::Camera).run_if(in_state(EngineMode::Playing)),
        );
}

/// Attached by game code, `offset` from its parent; let go of when play stops.
#[derive(Component)]
struct AttachedInPlay {
    offset: Transform,
}

/// An attached object catching up with its place rather than keeping to it:
/// `transform.set_attach_lag`.
#[derive(Component)]
struct AttachLag {
    location_speed: f32,
    rotation_speed: f32,
    /// Where it was put last frame, in the world; nothing until then.
    last: Option<Transform>,
}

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

    /// The root of the arm the player's view is on, as an object to attach
    /// things to: at the player's eyes and turned where they look, in first
    /// and third person alike (where [`CameraGroup::object`] is the view at
    /// the arm's end, pulled in by walls). What's attached to it moves with the
    /// eyes the same frame: a flashlight that shines from the player, not from
    /// the camera behind them. In first person it's where `object` is. Nothing
    /// if there's no player. Unreal: attaching to the character's
    /// `USpringArmComponent` (the camera boom) rather than its socket.
    pub fn arm_object(self) -> Option<Entity> {
        let world = &mut *self.ctx.ecs;
        let mut arms = world.query_filtered::<Entity, With<PlayerViewArm>>();
        if let Some(arm) = arms.iter(world).next() {
            return Some(arm);
        }
        let mut players = world.query_filtered::<(&Transform, &Character, &Pawn), With<PlayerController>>();
        let (player, character, pawn) = players.iter(world).next()?;
        let eyes = player.translation + Vec3::Y * character.eye_height;
        let look = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0);
        let at = Transform::from_translation(eyes).with_rotation(look);
        Some(world.spawn((Name::new("Player View Arm"), PlayerViewArm, at, Visibility::default())).id())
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
        world.entity_mut(child).insert((ChildOf(parent), offset, AttachedInPlay { offset }));
    }

    /// Lets an attached object catch up with its place instead of keeping to
    /// it, for things that should feel carried: it moves toward its place
    /// `location_speed` and turns toward its turn `rotation_speed` (each the
    /// share of the way it closes a second, as `1 - e^(-speed * seconds)`;
    /// 0 keeps it there at once, the default). Kept through `attach` and
    /// `detach` until play stops; worked out after the player's view has moved,
    /// so a lag of 0 still follows the view the same frame. Unreal:
    /// `USpringArmComponent::CameraLagSpeed` and `CameraRotationLagSpeed`
    /// (`bEnableCameraLag`, `bEnableCameraRotationLag`).
    pub fn set_attach_lag(self, child: Entity, location_speed: f32, rotation_speed: f32) {
        let world = &mut *self.ctx.ecs;
        let Ok(mut entity) = world.get_entity_mut(child) else {
            return;
        };
        // Below 0 and NaN count as 0.
        let (location_speed, rotation_speed) = (location_speed.max(0.0), rotation_speed.max(0.0));
        if location_speed == 0.0 && rotation_speed == 0.0 {
            entity.remove::<AttachLag>();
            // Back in its place.
            if let Some(offset) = entity.get::<AttachedInPlay>().map(|a| a.offset) {
                entity.insert(offset);
            }
            return;
        }
        match entity.get_mut::<AttachLag>() {
            Some(mut lag) => (lag.location_speed, lag.rotation_speed) = (location_speed, rotation_speed),
            None => {
                entity.insert(AttachLag { location_speed, rotation_speed, last: None });
            }
        }
    }

    /// Lets go of an attached object where it is now. Nothing if it isn't
    /// attached. Unreal: `AActor::DetachFromActor`.
    pub fn detach(self, child: Entity) {
        let world = &mut *self.ctx.ecs;
        if world.get::<AttachedInPlay>(child).is_none() {
            return;
        }
        let place = world_transform(world, child);
        // A later attach starts from where it is then, not from here.
        if let Some(mut lag) = world.get_mut::<AttachLag>(child) {
            lag.last = None;
        }
        world.entity_mut(child).remove::<(ChildOf, AttachedInPlay)>().insert(place);
    }
}

/// An attached object was put at `offset` from what it's attached to
/// ([`crate::teleport`]): its place from now on, also with a lag. Nothing for one
/// that isn't attached.
pub(crate) fn set_attached_place(world: &mut World, child: Entity, offset: Transform) {
    let Some(mut attached) = world.get_mut::<AttachedInPlay>(child) else { return };
    attached.offset = offset;
    let place = world_transform(world, child);
    if let Some(mut lag) = world.get_mut::<AttachLag>(child) {
        lag.last = Some(place);
    }
}

/// Before the level is put back as it was.
fn detach_all(mut commands: Commands, attached: Query<Entity, Or<(With<AttachedInPlay>, With<AttachLag>)>>) {
    for entity in &attached {
        commands.entity(entity).remove::<(ChildOf, AttachedInPlay, AttachLag)>();
    }
}

/// Moves each attached object with a lag a share of the way to its place,
/// parents before what's attached to them.
fn follow_with_lag(world: &mut World, lagging: &mut QueryState<(Entity, &ChildOf), (With<AttachLag>, With<AttachedInPlay>)>) {
    let mut list: Vec<(usize, Entity, Entity)> = lagging
        .iter(world)
        .map(|(child, of)| {
            let mut depth = 0;
            let mut at = child;
            while let Some(up) = world.get::<ChildOf>(at) {
                at = up.parent();
                depth += 1;
            }
            (depth, child, of.parent())
        })
        .collect();
    if list.is_empty() {
        return;
    }
    list.sort();
    let dt = world.resource::<Time>().delta_secs();
    for (_, child, parent) in list {
        let parent_place = world_transform(world, parent);
        let offset = world.get::<AttachedInPlay>(child).map_or_else(Transform::default, |a| a.offset);
        let target = parent_place.mul_transform(offset);
        let Some(mut lag) = world.get_mut::<AttachLag>(child) else { continue };
        let share = |speed: f32| if speed > 0.0 { 1.0 - (-speed * dt).exp() } else { 1.0 };
        let now = match lag.last {
            None => target,
            Some(last) => Transform {
                translation: last.translation.lerp(target.translation, share(lag.location_speed)),
                rotation: last.rotation.slerp(target.rotation, share(lag.rotation_speed)),
                scale: target.scale,
            },
        };
        lag.last = Some(now);
        let local = Transform::from_matrix(parent_place.compute_matrix().inverse() * now.compute_matrix());
        world.entity_mut(child).insert(local);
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
    fn attached_things_can_catch_up_with_a_lag() {
        let mut app = test_app(60.0);
        let view = app.world_mut().spawn((Transform::from_xyz(0.0, 1.5, 0.0), PlayerCamera)).id();
        let thing = spawn_object(app.world_mut(), &solid(Shape::Cuboid { size: [0.2; 3] }, Transform::IDENTITY));
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        let hand = Transform::from_xyz(0.2, -0.25, 0.0);
        ctx.transform().attach(thing, view, hand);
        ctx.transform().set_attach_lag(thing, 0.0, 14.0);
        run(&mut app, 0.1);
        let placed = |app: &App| app.world().get::<GlobalTransform>(thing).unwrap().compute_transform();
        let yaw = |app: &App| placed(app).rotation.to_euler(EulerRot::YXZ).0;
        assert!(placed(&app).translation.abs_diff_eq(Vec3::new(0.2, 1.25, 0.0), 1e-4), "{:?}", placed(&app));

        // The view turns: it stays where the hand is at once, but turns after it.
        app.world_mut().get_mut::<Transform>(view).unwrap().rotation = Quat::from_rotation_y(1.0);
        run(&mut app, 0.05);
        let in_hand = Vec3::new(0.0, 1.5, 0.0) + Quat::from_rotation_y(1.0) * hand.translation;
        assert!(placed(&app).translation.abs_diff_eq(in_hand, 1e-4), "{:?}", placed(&app));
        let early = yaw(&app);
        assert!(early > 0.1 && early < 0.95, "lags behind: {early}");
        run(&mut app, 1.0);
        assert!((yaw(&app) - 1.0).abs() < 0.01, "caught up: {}", yaw(&app));

        // Moving with a lag too; without one it's in its place again at once.
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        ctx.transform().set_attach_lag(thing, 10.0, 0.0);
        ctx.get_mut::<Transform>(view).unwrap().translation.x = 2.0;
        run(&mut app, 0.05);
        let x = placed(&app).translation.x;
        assert!(x > in_hand.x + 0.2 && x < in_hand.x + 1.9, "on its way: {x}");
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        ctx.transform().set_attach_lag(thing, 0.0, 0.0);
        assert_eq!(ctx.get::<Transform>(thing), Some(&hand));
        run(&mut app, 0.05);
        assert!(placed(&app).translation.abs_diff_eq(in_hand + Vec3::X * 2.0, 1e-4));

        // Let go of and attached again, it starts from where it is then.
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        ctx.transform().set_attach_lag(thing, 5.0, 5.0);
        run(&mut app, 0.05);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        ctx.transform().detach(thing);
        assert!(ctx.get::<AttachLag>(thing).unwrap().last.is_none());
        stop(&mut app);
        assert!(app.world().get::<AttachLag>(thing).is_none(), "gone on Stop");
    }

    #[test]
    fn the_view_arm_is_at_the_eyes_while_the_view_is_pulled_in() {
        use crate::{
            character::{Character, Pawn},
            level::ObjectKind,
            player::PlayerController,
            testing::{floor, player_camera},
        };
        let mut app = test_app(60.0);
        let view = app.world_mut().spawn(player_camera()).id();
        spawn_object(app.world_mut(), &floor());
        // A wall a metre behind the player.
        spawn_object(app.world_mut(), &solid(Shape::Cuboid { size: [4.0, 3.0, 0.2] }, Transform::from_xyz(0.0, 1.5, 1.0)));
        let player = spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player));
        run(&mut app, 0.2);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: player };
        let arm = ctx.camera().arm_object().expect("there's a player");
        assert_eq!(ctx.camera().arm_object(), Some(arm), "the same one");
        ctx.camera().set_arm_length(4.5);
        ctx.get_mut::<Pawn>(player).unwrap().yaw = 0.3;
        run(&mut app, 0.1);
        // Every frame, not only those where the wall is in view.
        let mut backs = Vec::new();
        for _ in 0..4 {
            app.update();
            let view = app.world().get::<GlobalTransform>(view).unwrap().translation();
            backs.push(view.distance(Vec3::Y * app.world().get::<Character>(player).unwrap().eye_height));
        }
        assert!(backs.iter().all(|b| *b > 0.2 && *b < 1.0), "pulled in each frame: {backs:?}");

        let eyes = Vec3::Y * app.world().get::<Character>(player).unwrap().eye_height;
        let placed = |e: Entity| app.world().get::<GlobalTransform>(e).unwrap().compute_transform();
        let at = placed(arm);
        assert!(at.translation.abs_diff_eq(eyes, 1e-4), "at the eyes: {at:?}");
        assert!(at.rotation.angle_between(Quat::from_rotation_y(0.3)) < 1e-4, "turned where they look: {:?}", at.rotation.to_euler(EulerRot::YXZ));
        let back = placed(view).translation.distance(eyes);
        assert!(back > 0.2 && back < 1.0, "the view pulled in by the wall: {back}");
        assert!(app.world().get::<PlayerController>(player).is_some());

        // A hidden mesh behind the player doesn't pull the view in.
        let hidden = spawn_object(app.world_mut(), &solid(Shape::Cuboid { size: [4.0, 3.0, 0.2] }, Transform::from_xyz(0.0, 1.5, -1.0)));
        app.world_mut().entity_mut(hidden).insert(Visibility::Hidden);
        app.world_mut().get_mut::<Pawn>(player).unwrap().yaw = std::f32::consts::PI;
        run(&mut app, 0.1);
        for _ in 0..4 {
            app.update();
            let view = app.world().get::<GlobalTransform>(view).unwrap().translation();
            let back = view.distance(Vec3::Y * app.world().get::<Character>(player).unwrap().eye_height);
            assert!((back - 4.5).abs() < 0.01, "not held in by what's hidden: {back}");
        }
        // Shown again, it does.
        app.world_mut().entity_mut(hidden).insert(Visibility::Inherited);
        run(&mut app, 0.1);
        let back = app.world().get::<GlobalTransform>(view).unwrap().translation().distance(eyes);
        assert!(back > 0.2 && back < 1.0, "held in once shown: {back}");

        app.world_mut().despawn(player);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: view };
        assert_eq!(ctx.camera().arm_object(), Some(arm), "made once, then kept");
        app.world_mut().despawn(arm);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: view };
        assert_eq!(ctx.camera().arm_object(), None, "none made without a player");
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
