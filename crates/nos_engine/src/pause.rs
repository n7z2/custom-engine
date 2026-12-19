//! Pausing the game: the world stands still while a menu is open. Asked for by
//! game code (`world.set_paused`), from the next frame, until it's asked off or
//! play stops. Unreal: `UGameplayStatics::SetGamePaused`, `UWorld::IsPaused`.
//!
//! While paused the game's time stands still ([`Time`], the engine's clock in
//! every system that moves something), and with it physics, characters,
//! animations, particles, wind, sounds and videos. Classes get no `on_tick`,
//! but for those that ask to
//! ([`Actor::TICKS_WHEN_PAUSED`](crate::actor::Actor::TICKS_WHEN_PAUSED)), and
//! timers and routines wait. Widgets go on (their clicks, animations and text
//! boxes), so a menu works; events still arrive, and objects spawned begin, as
//! function calls and `SpawnActor` do in Unreal.

use bevy::{ecs::system::SystemParam, prelude::*, time::TimeSystem};

use crate::{actor::StopSet, EngineMode};

pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GamePause>()
            .add_systems(First, start_frame.before(TimeSystem))
            .add_systems(OnExit(EngineMode::Playing), end_pause.in_set(StopSet::Cleanup));
    }
}

/// Whether the game is paused.
#[derive(Resource, Default, Debug)]
pub struct GamePause {
    /// What game code asked for last.
    asked: bool,
    /// This frame is paused: what was asked for as it started, so every system
    /// of a frame agrees.
    now: bool,
}

/// Pauses the game or lets it go on, from the next frame; only while playing.
pub fn set_paused(world: &mut World, paused: bool) {
    let playing = world.get_resource::<State<EngineMode>>().is_some_and(|s| *s.get() == EngineMode::Playing);
    if playing {
        world.get_resource_or_init::<GamePause>().asked = paused;
    }
}

/// Whether game code has paused the game: what [`set_paused`] said last.
pub fn is_paused(world: &World) -> bool {
    world.get_resource::<GamePause>().is_some_and(|p| p.asked)
}

/// Whether this frame is paused, for code with the whole world.
pub(crate) fn frame_paused(world: &World) -> bool {
    world.get_resource::<GamePause>().is_some_and(|p| p.now)
}

/// A run condition: this frame isn't paused.
pub fn not_paused(pause: Option<Res<GamePause>>) -> bool {
    !pause.is_some_and(|p| p.now)
}

/// The seconds since the last frame, also while paused, for what goes on then
/// (`Time` gives 0): no more than the game's time ever moves on in one frame.
pub(crate) fn frame_seconds(world: &World) -> f32 {
    if frame_paused(world) {
        paused_seconds(world.resource::<Time<Real>>(), world.resource::<Time<Virtual>>())
    } else {
        world.resource::<Time>().delta_secs()
    }
}

fn paused_seconds(real: &Time<Real>, game: &Time<Virtual>) -> f32 {
    real.delta().min(game.max_delta()).as_secs_f32()
}

/// [`frame_seconds`] for a system.
#[derive(SystemParam)]
pub(crate) struct FrameClock<'w> {
    time: Res<'w, Time>,
    real: Res<'w, Time<Real>>,
    game: Res<'w, Time<Virtual>>,
    pause: Option<Res<'w, GamePause>>,
}

impl FrameClock<'_> {
    pub fn seconds(&self) -> f32 {
        if self.pause.as_ref().is_some_and(|p| p.now) {
            paused_seconds(&self.real, &self.game)
        } else {
            self.time.delta_secs()
        }
    }
}

/// As a frame starts, before its time is worked out.
fn start_frame(mut pause: ResMut<GamePause>, mut time: ResMut<Time<Virtual>>) {
    if pause.now == pause.asked {
        return;
    }
    pause.now = pause.asked;
    if pause.now {
        time.pause();
    } else {
        time.unpause();
    }
}

/// Stop ends a pause: the editor's time goes on.
fn end_pause(mut pause: ResMut<GamePause>, mut time: ResMut<Time<Virtual>>) {
    *pause = GamePause::default();
    time.unpause();
}

#[cfg(test)]
mod tests {
    use bevy::input::ButtonState;
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::{
        actor::{send_event, Actor, ActorAppExt, ActorContext, ActorData, ClassFields, Routine},
        character::Character,
        level::{spawn_object, LevelObjectData, ObjectKind, Shape},
        physics::PhysicsProp,
        testing::{floor, key, run, solid, stop, test_app},
    };

    /// Counts what reaches it: a class of the game, which a pause stops.
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    struct Worker {
        #[serde(skip)]
        begun: u32,
        #[serde(skip)]
        ticks: u32,
        #[serde(skip)]
        beats: u32,
        #[serde(skip)]
        soon: u32,
        #[serde(skip)]
        steps: u32,
        #[serde(skip)]
        events: u32,
        /// The actions "Run" and "Jump" it saw start and complete.
        #[serde(skip)]
        seen: Vec<String>,
        /// What it read of "Run" in an event.
        #[serde(skip)]
        run_in_event: bool,
    }

    impl Actor for Worker {
        fn on_begin(&mut self, ctx: &mut ActorContext) {
            self.begun += 1;
            ctx.timers().every(0.1, Worker::beat);
            ctx.routines().start(Routine::new().wait(0.5).then(Worker::step).wait_until(Worker::ready).then(Worker::step));
        }
        fn on_tick(&mut self, ctx: &mut ActorContext, _dt: f32) {
            self.ticks += 1;
            read_actions(ctx, &mut self.seen);
        }
        fn on_event(&mut self, ctx: &mut ActorContext, _name: &str, _from: Entity) {
            self.events += 1;
            self.run_in_event = ctx.input().is_action_down("Run");
            ctx.timers().after(0.0, Worker::called_soon);
        }
    }

    impl Worker {
        fn beat(&mut self, _: &mut ActorContext) {
            self.beats += 1;
        }
        fn called_soon(&mut self, _: &mut ActorContext) {
            self.soon += 1;
        }
        fn step(&mut self, _: &mut ActorContext) {
            self.steps += 1;
        }
        fn ready(&mut self, _: &mut ActorContext) -> bool {
            true
        }
    }

    fn read_actions(ctx: &mut ActorContext, seen: &mut Vec<String>) {
        for action in ["Run", "Jump"] {
            if ctx.input().action_started(action) {
                seen.push(format!("{action} started"));
            }
            if ctx.input().action_completed(action) {
                seen.push(format!("{action} completed"));
            }
        }
    }

    /// A menu's class: goes on while paused.
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    struct Menu {
        #[serde(skip)]
        ticks: u32,
        #[serde(skip)]
        seconds: f32,
        #[serde(skip)]
        beats: u32,
        #[serde(skip)]
        seen: Vec<String>,
    }

    impl Actor for Menu {
        const TICKS_WHEN_PAUSED: bool = true;

        fn on_begin(&mut self, ctx: &mut ActorContext) {
            ctx.timers().every(0.1, Menu::beat);
            for (action, key) in [("Run", KeyCode::ShiftLeft), ("Jump", KeyCode::Space)] {
                ctx.input().bind_key("Test", action, key, Vec3::X);
            }
            ctx.input().add_context("Test", 0, true);
        }
        fn on_tick(&mut self, ctx: &mut ActorContext, dt: f32) {
            assert_eq!(dt, ctx.world().delta_seconds());
            self.ticks += 1;
            self.seconds += dt;
            read_actions(ctx, &mut self.seen);
        }
    }

    impl Menu {
        fn beat(&mut self, _: &mut ActorContext) {
            self.beats += 1;
        }
    }

    fn of_class(class: &str) -> LevelObjectData {
        LevelObjectData::new(class, Transform::IDENTITY, ObjectKind::Empty).with_actor(ActorData::new(class))
    }

    fn app() -> (App, Entity, Entity) {
        let mut app = test_app(60.0);
        app.add_actor::<Worker>().add_actor::<Menu>();
        let menu = spawn_object(app.world_mut(), &of_class("Menu"));
        let worker = spawn_object(app.world_mut(), &of_class("Worker"));
        (app, worker, menu)
    }

    /// As game code says it.
    fn pause(app: &mut App, by: Entity, paused: bool) {
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: by };
        ctx.world().set_paused(paused);
        assert_eq!(ctx.world().is_paused(), paused, "said at once");
    }

    fn now(app: &mut App, by: Entity) -> f32 {
        ActorContext { ecs: app.world_mut(), entity: by }.world().time_seconds()
    }

    #[test]
    fn a_paused_game_stands_still_but_for_classes_that_tick_then() {
        let (mut app, worker, menu) = app();
        let counts = |app: &App| {
            let w = app.world().get::<Worker>(worker).unwrap();
            (w.ticks, w.beats, w.steps)
        };
        run(&mut app, 0.3);
        let (before, at) = (counts(&app), now(&mut app, menu));
        assert!(before.0 > 10 && before.1 >= 2 && before.2 == 0, "{before:?}");
        let (ticks, beats, seconds) = {
            let m = app.world().get::<Menu>(menu).unwrap();
            (m.ticks, m.beats, m.seconds)
        };

        pause(&mut app, menu, true);
        run(&mut app, 1.0);
        assert_eq!(counts(&app), before, "no on_tick, timer or routine");
        assert_eq!(now(&mut app, menu), at, "the game's time stands still");
        let m = app.world().get::<Menu>(menu).unwrap();
        assert_eq!((m.ticks, m.beats), (ticks + 60, beats), "its on_tick goes on, its timers wait");
        assert!((m.seconds - seconds - 1.0).abs() < 0.01, "with the seconds that passed: {}", m.seconds - seconds);

        pause(&mut app, menu, false);
        run(&mut app, 0.5);
        let after = counts(&app);
        assert_eq!(after.0, before.0 + 30);
        assert!((4..=6).contains(&(after.1 - before.1)), "timers from where they were: {after:?}");
        assert_eq!(after.2, 2, "and the routine");
        assert!((now(&mut app, menu) - at - 0.5).abs() < 0.02);
    }

    #[test]
    fn events_and_new_objects_come_while_paused_but_not_their_timers() {
        let (mut app, worker, menu) = app();
        run(&mut app, 0.1);
        pause(&mut app, menu, true);
        run(&mut app, 0.1);
        send_event(app.world_mut(), worker, "poke");
        let made = ActorContext { ecs: app.world_mut(), entity: menu }.world().spawn(&of_class("Worker")).unwrap();
        run(&mut app, 0.2);
        let w = app.world().get::<Worker>(worker).unwrap();
        assert_eq!((w.events, w.soon), (1, 0), "told at once; the timer it set for the next frame waits");
        let new = app.world().get::<Worker>(made).unwrap();
        assert_eq!((new.begun, new.ticks), (1, 0));
        pause(&mut app, menu, false);
        run(&mut app, 0.1);
        assert_eq!(app.world().get::<Worker>(worker).unwrap().soon, 1);
        assert!(app.world().get::<Worker>(made).unwrap().ticks > 0);
    }

    #[test]
    fn physics_and_characters_hang_where_they_were() {
        let mut app = test_app(60.0);
        spawn_object(app.world_mut(), &floor());
        let mut crate_ = solid(Shape::Cuboid { size: [1.0; 3] }, Transform::from_xyz(0.0, 12.0, 0.0));
        crate_.physics = Some(PhysicsProp::default());
        let crate_ = spawn_object(app.world_mut(), &crate_);
        let walker = app.world_mut().spawn((Character::default(), Transform::from_xyz(3.0, 12.0, 0.0))).id();
        let heights = |app: &App| [crate_, walker].map(|e| app.world().get::<Transform>(e).unwrap().translation.y);
        run(&mut app, 0.7);
        let before = heights(&app);
        assert!(before.iter().all(|y| *y < 11.9), "falling: {before:?}");
        pause(&mut app, walker, true);
        app.update();
        let held = heights(&app);
        run(&mut app, 1.0);
        assert_eq!(heights(&app), held);
        pause(&mut app, walker, false);
        run(&mut app, 0.2);
        let after = heights(&app);
        assert!(after[0] < held[0] - 0.5 && after[1] < held[1] - 0.5, "as fast as before: {held:?} {after:?}");
    }

    #[test]
    fn a_key_let_go_of_while_paused_goes_up_once_the_game_goes_on() {
        let (mut app, worker, menu) = app();
        run(&mut app, 0.1);
        key(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed);
        run(&mut app, 0.1);
        pause(&mut app, menu, true);
        run(&mut app, 0.1);
        send_event(app.world_mut(), worker, "read");
        key(&mut app, KeyCode::ShiftLeft, ButtonState::Released);
        // Pressed and let go of within the pause: only the menu sees it.
        key(&mut app, KeyCode::Space, ButtonState::Pressed);
        run(&mut app, 0.1);
        key(&mut app, KeyCode::Space, ButtonState::Released);
        run(&mut app, 0.1);
        let seen = |app: &App| app.world().get::<Worker>(worker).unwrap().seen.clone();
        assert_eq!(seen(&app), ["Run started"]);
        assert!(!app.world().get::<Worker>(worker).unwrap().run_in_event, "no action does anything for it");
        let all = ["Run started", "Run completed", "Jump started", "Jump completed"];
        assert_eq!(app.world().get::<Menu>(menu).unwrap().seen, all);

        pause(&mut app, menu, false);
        run(&mut app, 0.1);
        assert_eq!(seen(&app), ["Run started", "Run completed"], "so it doesn't run on");
        assert_eq!(app.world().get::<Menu>(menu).unwrap().seen, all, "told once each");
    }

    #[test]
    fn stop_ends_a_pause_and_the_editor_has_none() {
        let (mut app, _, menu) = app();
        run(&mut app, 0.1);
        pause(&mut app, menu, true);
        run(&mut app, 0.1);
        stop(&mut app);
        assert!(!is_paused(app.world()) && !frame_paused(app.world()));
        app.update();
        assert!(app.world().resource::<Time>().delta_secs() > 0.0, "the editor's time goes on");
        set_paused(app.world_mut(), true);
        app.update();
        assert!(!is_paused(app.world()) && !frame_paused(app.world()), "only while playing");
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        run(&mut app, 0.1);
        assert!(app.world().get::<Menu>(menu).unwrap().beats == 0 && now(&mut app, menu) > 0.05, "played again, it goes");
    }
}
