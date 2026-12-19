//! Sending characters to a place or an object, like Unreal's AI moves
//! (`AAIController::MoveToLocation` / `MoveToActor`, carried out by its path
//! following). Game code asks with `nav.move_to` (see
//! [`crate::actor::group::NavGroup`]) and hears how it ended in `on_move_done`.
//!
//! For now a move goes straight at its goal: finding a way around walls comes
//! with navigation meshes (roadmap). Each frame the move adds its input to the
//! character's [`Pawn`], as Unreal's path following does through the movement
//! component, so it works with whatever else moves the character.

use bevy::{ecs::entity_disabling::Disabled, prelude::*};

use crate::{
    actor::{call_actor, Call, PlaySet, StopSet},
    character::{move_characters, Character, CharacterMotion, Pawn},
    physics::CollisionReady,
    teleport::ObjectHeld,
    EngineMode,
};

pub struct NavPlugin;

impl Plugin for NavPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            follow_moves.in_set(PlaySet::Movement).before(move_characters),
        )
        .add_systems(OnExit(EngineMode::Playing), forget_moves.in_set(StopSet::Cleanup));
    }
}

/// What `nav.move_to` gives back. Unreal: `EPathFollowingRequestResult`
/// (`Failed`, `AlreadyAtGoal`, `RequestSuccessful`), in the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum MoveResult {
    /// It can't go: it isn't a character, or the goal isn't there.
    Failed = 0,
    /// It's already there; nothing to do. `on_move_done(Arrived)` still comes.
    AtGoal = 1,
    /// It's on its way; `on_move_done` says how it ended.
    Done = 2,
}

/// How a move ended, given to `on_move_done`. Unreal: `EPathFollowingResult`
/// (`Success`, `Blocked`, `Aborted`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum MoveEnd {
    /// Within the distance asked for.
    Arrived = 0,
    /// Something in the way: it moved less than [`BLOCKED_DISTANCE`] in
    /// [`BLOCKED_SECONDS`].
    Blocked = 1,
    /// `nav.stop()`, or the object it went to was removed.
    Stopped = 2,
}

impl MoveEnd {
    /// From its number in the C API; `None` if it isn't one.
    pub fn from_index(index: u32) -> Option<Self> {
        [Self::Arrived, Self::Blocked, Self::Stopped].get(index as usize).copied()
    }
}

/// A move ends `Blocked` when it moved less than [`BLOCKED_DISTANCE`] in this
/// many seconds. (Unreal's path following samples where it is the same way.)
pub const BLOCKED_SECONDS: f32 = 1.0;
/// Metres; see [`BLOCKED_SECONDS`].
pub const BLOCKED_DISTANCE: f32 = 0.1;
/// Arriving counts this much nearer than asked, so a move to exactly a point
/// still ends.
const SLACK: f32 = 0.01;

/// Where a move goes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Place(Vec3),
    /// Followed as it moves, like Unreal's `MoveToActor`.
    Object(Entity),
}

/// A move under way (Unreal: the path following component's current request).
#[derive(Component, Clone, Copy, Debug)]
struct Moving {
    goal: Goal,
    within: f32,
    /// For telling when it's blocked: where it was, and how long it has
    /// been trying since.
    checked_at: Vec3,
    trying_for: f32,
}

/// An ending to report in `on_move_done` this frame, unless a new move starts
/// first: from `nav.stop()`, or a move that was already at its goal.
#[derive(Component, Clone, Copy, Debug)]
struct MoveEnding(MoveEnd);

/// Starts a move of `me`; a move under way is replaced without an
/// `on_move_done` (Unreal calls it with `Aborted` first; here the event would
/// only come after the new move had begun, and be taken for its end).
fn request(world: &mut World, me: Entity, goal: Goal, within: f32) -> MoveResult {
    let Some(character) = world.get::<Character>(me) else {
        return MoveResult::Failed;
    };
    let height = character.height;
    let (Some(target), Some(at)) = (goal_location(world, goal), world.get::<Transform>(me).map(|t| t.translation))
    else {
        return MoveResult::Failed;
    };
    if !target.is_finite() || within.is_nan() {
        return MoveResult::Failed;
    }
    let within = within.max(0.0);
    let mut entity = world.entity_mut(me);
    entity.remove::<(Moving, MoveEnding)>();
    if reached(at, target, within, height) {
        entity.insert(MoveEnding(MoveEnd::Arrived));
        return MoveResult::AtGoal;
    }
    entity.insert(Moving { goal, within, checked_at: at, trying_for: 0.0 });
    MoveResult::Done
}

pub(crate) fn move_to(world: &mut World, me: Entity, place: Vec3, within: f32) -> MoveResult {
    request(world, me, Goal::Place(place), within)
}

pub(crate) fn move_to_object(world: &mut World, me: Entity, goal: Entity, within: f32) -> MoveResult {
    if goal == me {
        return MoveResult::Failed;
    }
    request(world, me, Goal::Object(goal), within)
}

/// Ends the move under way with `on_move_done(Stopped)`; nothing if there's none.
pub(crate) fn stop(world: &mut World, me: Entity) {
    let Ok(mut entity) = world.get_entity_mut(me) else { return };
    if entity.take::<Moving>().is_some() {
        entity.insert(MoveEnding(MoveEnd::Stopped));
    }
}

/// Whether a move of `me` is under way.
#[cfg(test)]
fn is_moving(world: &World, me: Entity) -> bool {
    world.get::<Moving>(me).is_some()
}

fn goal_location(world: &World, goal: Goal) -> Option<Vec3> {
    match goal {
        Goal::Place(place) => Some(place),
        Goal::Object(object) => {
            let object = world.get_entity(object).ok().filter(|e| !e.contains::<Disabled>())?;
            Some(object.get::<GlobalTransform>().map_or_else(
                || object.get::<Transform>().map(|t| t.translation),
                |t| Some(t.translation()),
            )?)
        }
    }
}

/// Close enough across, and not a floor above or below (Unreal checks the
/// acceptance radius across and the agent's height up and down).
fn reached(at: Vec3, target: Vec3, within: f32, height: f32) -> bool {
    let across = (target - at).with_y(0.0).length();
    across <= within + SLACK && (target.y - at.y).abs() <= height
}

/// Reports endings asked for in events, then moves every character with a move
/// one frame on: adds its input toward the goal, or ends it.
fn follow_moves(
    world: &mut World,
    endings: &mut QueryState<(Entity, &MoveEnding)>,
    moving: &mut QueryState<Entity, With<Moving>>,
) {
    let ended: Vec<(Entity, MoveEnd)> = endings.iter(world).map(|(e, end)| (e, end.0)).collect();
    for (e, how) in ended {
        world.entity_mut(e).remove::<MoveEnding>();
        call_actor(world, e, Call::MoveDone(how));
    }

    let ready = world.resource::<CollisionReady>().is_ready();
    let dt = world.resource::<Time>().delta_secs();
    let moving: Vec<Entity> = moving.iter(world).collect();
    for e in moving {
        let Some(mut m) = world.get::<Moving>(e).copied() else { continue };
        let (Some(at), Some(character)) = (world.get::<Transform>(e).map(|t| t.translation), world.get::<Character>(e))
        else {
            continue;
        };
        let character = character.clone();
        let end = match goal_location(world, m.goal) {
            None => Some(MoveEnd::Stopped),
            Some(target) if reached(at, target, m.within, character.height) => Some(MoveEnd::Arrived),
            Some(target) => {
                // Only while it can really move: not while the level loads, or a
                // tool holds it.
                let mut blocked = false;
                if ready && world.get::<CharacterMotion>(e).is_some() && world.get::<ObjectHeld>(e).is_none() {
                    m.trying_for += dt;
                    if m.trying_for >= BLOCKED_SECONDS {
                        blocked = at.distance(m.checked_at) < BLOCKED_DISTANCE;
                        m.checked_at = at;
                        m.trying_for = 0.0;
                    }
                }
                if !blocked {
                    world.entity_mut(e).insert(m);
                    add_input_toward(world, e, at, target, &character, dt);
                }
                blocked.then_some(MoveEnd::Blocked)
            }
        };
        if let Some(how) = end {
            world.entity_mut(e).remove::<Moving>();
            call_actor(world, e, Call::MoveDone(how));
        }
    }
}

/// Full speed toward the goal; less in the last frame, so it doesn't overshoot.
fn add_input_toward(world: &mut World, e: Entity, at: Vec3, target: Vec3, character: &Character, dt: f32) {
    let Some(mut pawn) = world.get_mut::<Pawn>(e) else { return };
    let way = (target - at).with_y(0.0);
    let step = character.walk_speed * dt;
    let scale = if step > 0.0 { (way.length() / step).min(1.0) } else { 1.0 };
    pawn.movement += way.normalize_or_zero() * scale;
}

fn forget_moves(mut commands: Commands, moves: Query<Entity, Or<(With<Moving>, With<MoveEnding>)>>) {
    for e in &moves {
        commands.entity(e).remove::<(Moving, MoveEnding)>();
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::{
        actor::{Actor, ActorAppExt, ActorContext, ActorData, ClassFields},
        level::{spawn_object, LevelObjectData, ObjectKind, Shape},
        testing::{floor, run, solid, stop, test_app},
    };

    /// Goes where its fields say and writes down how each move ended.
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    #[require(Character)]
    struct Goer {
        x: f32,
        z: f32,
        within: f32,
        /// An object to go to instead of the place.
        follow: String,
        /// Stop after this many seconds; 0 never.
        stop_after: f32,
        #[serde(skip)]
        asked: Option<MoveResult>,
    }

    #[derive(Resource, Default)]
    struct Ended(Vec<MoveEnd>);

    impl Actor for Goer {
        fn on_begin(&mut self, ctx: &mut ActorContext) {
            ctx.movement().set_max_walk_speed(2.0);
            self.asked = Some(match ctx.world().find(&self.follow) {
                Some(object) => ctx.nav().move_to_object(object, self.within),
                None => ctx.nav().move_to(Vec3::new(self.x, 0.0, self.z), self.within),
            });
        }
        fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
            if self.stop_after > 0.0 && ctx.world().time_seconds() >= self.stop_after {
                ctx.nav().stop();
            }
        }
        fn on_move_done(&mut self, ctx: &mut ActorContext, how: MoveEnd) {
            ctx.ecs.resource_mut::<Ended>().0.push(how);
        }
    }

    fn app() -> App {
        let mut app = test_app(60.0);
        app.init_resource::<Ended>().add_actor::<Goer>();
        spawn_object(app.world_mut(), &floor());
        app
    }

    fn goer(app: &mut App, fields: &[(&str, &str)]) -> Entity {
        let mut actor = ActorData::new("Goer");
        for (field, value) in fields {
            actor.set(field, value).unwrap();
        }
        let data = LevelObjectData::new("Goer", Transform::IDENTITY, ObjectKind::Mannequin).with_actor(actor);
        spawn_object(app.world_mut(), &data)
    }

    fn ended(app: &App) -> Vec<MoveEnd> {
        app.world().resource::<Ended>().0.clone()
    }

    #[test]
    fn walks_to_a_place_at_its_speed_and_says_it_arrived() {
        let mut app = app();
        let g = goer(&mut app, &[("x", "3.0"), ("within", "0.5")]);
        run(&mut app, 1.0);
        assert_eq!(app.world().get::<Goer>(g).unwrap().asked, Some(MoveResult::Done));
        let x = app.world().get::<Transform>(g).unwrap().translation.x;
        assert!(x > 0.5 && x < 2.1, "at 2 m/s, once the level is ready: {x}");
        assert!(ended(&app).is_empty());
        run(&mut app, 2.0);
        let x = app.world().get::<Transform>(g).unwrap().translation.x;
        assert!((2.45..2.6).contains(&x), "stops within 0.5 m: {x}");
        assert_eq!(ended(&app), [MoveEnd::Arrived]);
        // Its input was for those frames only.
        run(&mut app, 0.5);
        let still = app.world().get::<Transform>(g).unwrap().translation.x;
        assert!((still - x).abs() < 0.01, "{x} -> {still}");

        stop(&mut app);
        assert!(!is_moving(app.world(), g));
    }

    #[test]
    fn already_there_and_impossible_moves() {
        let mut app = app();
        let g = goer(&mut app, &[("x", "0.2"), ("within", "0.5")]);
        run(&mut app, 0.1);
        assert_eq!(app.world().get::<Goer>(g).unwrap().asked, Some(MoveResult::AtGoal));
        assert_eq!(ended(&app), [MoveEnd::Arrived], "reported like Unreal's immediate finish");

        // Not a character.
        let thing = spawn_object(app.world_mut(), &LevelObjectData::new("Thing", Transform::IDENTITY, ObjectKind::Empty));
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        assert_eq!(ctx.nav().move_to(Vec3::X * 5.0, 0.1), MoveResult::Failed);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: g };
        assert_eq!(ctx.nav().move_to_object(Entity::PLACEHOLDER, 0.1), MoveResult::Failed);
        assert_eq!(ctx.nav().move_to(Vec3::NAN, 0.1), MoveResult::Failed);
        ctx.nav().stop(); // nothing under way: no event
        run(&mut app, 0.1);
        assert_eq!(ended(&app), [MoveEnd::Arrived]);
    }

    #[test]
    fn follows_an_object_until_it_is_removed() {
        let mut app = app();
        let target = spawn_object(
            app.world_mut(),
            &LevelObjectData::new("Target", Transform::from_xyz(0.0, 0.0, -6.0), ObjectKind::Empty),
        );
        let g = goer(&mut app, &[("follow", "\"Target\""), ("within", "1.0")]);
        run(&mut app, 0.5);
        app.world_mut().get_mut::<Transform>(target).unwrap().translation = Vec3::new(6.0, 0.0, -6.0);
        run(&mut app, 0.5);
        let at = app.world().get::<Transform>(g).unwrap().translation;
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: g };
        ctx.world().despawn(target);
        run(&mut app, 0.1);
        assert!(at.x > 0.1, "turned toward where it went: {at}");
        assert_eq!(ended(&app), [MoveEnd::Stopped]);
    }

    #[test]
    fn a_wall_blocks_it_and_stop_stops_it() {
        let mut app = app();
        let wall = solid(Shape::Cuboid { size: [4.0, 2.0, 0.2] }, Transform::from_xyz(0.0, 1.0, -1.5));
        spawn_object(app.world_mut(), &wall);
        goer(&mut app, &[("z", "-5.0")]);
        run(&mut app, 3.0);
        assert_eq!(ended(&app), [MoveEnd::Blocked]);

        let mut app = self::app();
        let g = goer(&mut app, &[("z", "-50.0"), ("stop_after", "0.6")]);
        run(&mut app, 1.0);
        assert_eq!(ended(&app), [MoveEnd::Stopped]);
        let z = app.world().get::<Transform>(g).unwrap().translation.z;
        run(&mut app, 0.5);
        assert_eq!(app.world().get::<Transform>(g).unwrap().translation.z, z, "stopped");
    }
}
