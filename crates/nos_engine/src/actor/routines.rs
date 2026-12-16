//! Routines: steps of an actor run one after another, with waits between them,
//! like Unreal's latent actions (`Delay` and the `FLatentActionManager`) and
//! Unity's coroutines (`StartCoroutine` with `WaitForSeconds` / `WaitUntil`):
//! "call A, wait 2 s, call B, wait until the door is open, call C".
//!
//! Built on [timers](super::timers): a wait is a timer of the actor. A routine
//! belongs to the actor that started it and calls back into it; like its
//! timers, it's gone when the actor ends (removed, or play stops).
//!
//! Called routines, not sequences: a sequence is the Timeline's asset
//! (`anim::sequence::Sequence`, `.sequence.ron`).

use std::{any::Any, cell::Cell, sync::Arc};

use bevy::prelude::*;

use super::{group::RoutinesGroup, timers::Callback, Actor, ActorContext, Call, Driver, StopSet, TimerFunction};
use crate::EngineMode;

pub(super) fn build(app: &mut App) {
    app.init_resource::<Routines>()
        .add_systems(OnExit(EngineMode::Playing), clear_all.in_set(StopSet::Cleanup));
}

/// Which routine: what `routines.start` gives, for `routines.cancel`. The
/// default is none. Unreal has no handle (a latent action is found by its
/// object and UUID); Unity: `Coroutine`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RoutineHandle(pub(crate) u64);

impl RoutineHandle {
    /// No routine: what a routine that couldn't start gives.
    pub const NONE: RoutineHandle = RoutineHandle(0);

    /// True if this names no routine (it was never started, or couldn't be).
    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}

/// A function of class `T` a routine asks whether to go on: `Self::is_open` for
/// `fn is_open(&mut self, ctx: &mut ActorContext) -> bool`.
pub type ConditionFunction<T> = for<'a, 'b, 'w> fn(&'a mut T, &'b mut ActorContext<'w>) -> bool;

enum Step<T> {
    Wait(f32),
    Call(TimerFunction<T>),
    WaitUntil(ConditionFunction<T>),
    WaitForEvent(String),
}

/// The steps of a routine, for `ctx.routines().start(...)`, written one after
/// another: `Routine::new().then(Self::lights_off).wait(0.5).then(Self::scream)`.
/// Unreal: latent nodes chained in a Blueprint (`Delay`); Unity: an
/// `IEnumerator` with `yield return`.
pub struct Routine<T> {
    steps: Vec<Step<T>>,
}

impl<T: Actor> Default for Routine<T> {
    fn default() -> Self {
        Self { steps: Vec::new() }
    }
}

impl<T: Actor> Routine<T> {
    /// A routine with no steps yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Waits `seconds` (0 or less: until the next frame), as a timer does.
    /// Unreal: `UKismetSystemLibrary::Delay`; Unity: `WaitForSeconds`.
    pub fn wait(mut self, seconds: f32) -> Self {
        self.steps.push(Step::Wait(seconds.max(0.0)));
        self
    }

    /// Calls `function` of this actor, then goes on at once. Unreal: the node
    /// after a latent one; Unity: the code after a `yield`.
    pub fn then(mut self, function: TimerFunction<T>) -> Self {
        self.steps.push(Step::Call(function));
        self
    }

    /// Asks `condition` once a frame, the first time at once, and goes on when
    /// it gives true. Unity: `WaitUntil`; Unreal has no such node (a looping
    /// timer that checks).
    pub fn wait_until(mut self, condition: ConditionFunction<T>) -> Self {
        self.steps.push(Step::WaitUntil(condition));
        self
    }

    /// Waits until this actor is sent the event `name` (`events.send`); its
    /// `on_event` still gets it. Only an event that arrives while the routine
    /// waits here counts; events arrive the frame after they're sent, so one
    /// sent just before the wait (by this actor too) can count, and the event
    /// whose `on_event` started the routine doesn't. Unreal: a gameplay
    /// ability's `WaitGameplayEvent`; Unity has none (`WaitUntil` on a flag).
    pub fn wait_for_event(mut self, name: &str) -> Self {
        self.steps.push(Step::WaitForEvent(name.to_owned()));
        self
    }

    fn kinds(&self) -> Vec<StepKind> {
        self.steps
            .iter()
            .map(|step| match step {
                Step::Wait(seconds) => StepKind::Wait(*seconds),
                Step::Call(_) => StepKind::Call,
                Step::WaitUntil(_) => StepKind::WaitUntil,
                Step::WaitForEvent(name) => StepKind::WaitForEvent(name.clone()),
            })
            .collect()
    }
}

/// Runs step `index` of a Rust class's routine (a call or a condition): true
/// if the routine goes on.
pub(crate) fn run_rust_step<T: Actor>(actor: &mut T, ctx: &mut ActorContext, steps: &(dyn Any + Send + Sync), index: usize) -> bool {
    let Some(routine) = steps.downcast_ref::<Routine<T>>() else { return true };
    match routine.steps.get(index) {
        Some(Step::Call(function)) => {
            function(actor, ctx);
            true
        }
        Some(Step::WaitUntil(condition)) => condition(actor, ctx),
        _ => true,
    }
}

/// What the engine knows of a step; the class keeps the functions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum StepKind {
    Wait(f32),
    /// Calls the class: done at once.
    Call,
    /// Asks the class once a frame.
    WaitUntil,
    WaitForEvent(String),
}

/// Told to a routine waiting at a [`StepKind::Wait`] by its timer.
pub(crate) struct Wake(RoutineHandle);

struct Running {
    handle: RoutineHandle,
    owner: Entity,
    steps: Vec<StepKind>,
    /// The step it's at.
    at: usize,
    /// The timer of the wait it's at, once set.
    timer: Option<super::TimerHandle>,
    /// The wait it's at is over, or the event it waits for came.
    over: bool,
    /// A Rust class's [`Routine`], whose functions the steps call; none for C++.
    functions: Option<Callback>,
}

/// Every routine started while playing.
#[derive(Resource)]
pub(crate) struct Routines {
    /// The next handle. Never reset, so an old handle never names a new routine.
    next: u64,
    list: Vec<Running>,
}

impl Default for Routines {
    fn default() -> Self {
        Self { next: 1, list: Vec::new() }
    }
}

impl Routines {
    fn find_mut(&mut self, handle: RoutineHandle) -> Option<&mut Running> {
        self.list.iter_mut().find(|r| r.handle == handle)
    }

    /// A wait's timer ran out: the routine goes on at its owner's turn.
    pub(crate) fn wake(&mut self, wake: &Wake) {
        if let Some(running) = self.find_mut(wake.0) {
            running.over = true;
        }
    }

    /// `owner` was sent the event `name`: routines waiting for it go on.
    pub(crate) fn hear(&mut self, owner: Entity, name: &str) {
        for running in self.list.iter_mut().filter(|r| r.owner == owner) {
            if matches!(running.steps.get(running.at), Some(StepKind::WaitForEvent(n)) if n == name) {
                running.over = true;
            }
        }
    }

    /// Every routine of an actor gone: it was removed or ended (its timers go
    /// with the actor's).
    pub(crate) fn clear_for(&mut self, owner: Entity) {
        self.list.retain(|r| r.owner != owner);
    }
}

/// A wait's timer is one of this: it wakes the routine instead of calling the class.
pub(crate) fn as_wake(callback: Option<&(dyn Any + Send + Sync)>) -> Option<&Wake> {
    callback.and_then(|c| c.downcast_ref::<Wake>())
}

fn clear_all(mut routines: ResMut<Routines>) {
    routines.list.clear();
}

/// Sets the timer of the wait `handle` is at, if it's at one without a timer yet.
fn start_wait(world: &mut World, owner: Entity, handle: RoutineHandle) {
    let mut routines = world.resource_mut::<Routines>();
    let Some(running) = routines.find_mut(handle) else { return };
    let (Some(StepKind::Wait(seconds)), None) = (running.steps.get(running.at), running.timer) else { return };
    let seconds = *seconds;
    let mut ctx = ActorContext { ecs: world, entity: owner };
    let timer = ctx.timers().set(seconds, false, Some(Arc::new(Wake(handle))));
    if let Some(running) = world.resource_mut::<Routines>().find_mut(handle) {
        running.timer = Some(timer);
    }
}

/// The routines of `owner` go as far as they can this frame, in the order they
/// were started: calls are made, a wait that's over or a condition that's
/// true goes on to the next step.
pub(crate) fn run_routines(world: &mut World, owner: Entity, driver: &Driver) {
    let handles: Vec<RoutineHandle> =
        world.resource::<Routines>().list.iter().filter(|r| r.owner == owner).map(|r| r.handle).collect();
    for handle in handles {
        run_routine(world, owner, handle, driver);
    }
}

fn run_routine(world: &mut World, owner: Entity, handle: RoutineHandle, driver: &Driver) {
    loop {
        let mut routines = world.resource_mut::<Routines>();
        // Cancelled, or its actor removed, by an earlier step.
        let Some(running) = routines.find_mut(handle) else { return };
        let index = running.at;
        let Some(step) = running.steps.get(index).cloned() else {
            routines.list.retain(|r| r.handle != handle);
            return;
        };
        match step {
            StepKind::Wait(_) | StepKind::WaitForEvent(_) => {
                if !running.over {
                    drop(routines);
                    start_wait(world, owner, handle);
                    return;
                }
                running.over = false;
                running.timer = None;
                running.at += 1;
            }
            StepKind::Call | StepKind::WaitUntil => {
                let functions = running.functions.clone();
                drop(routines);
                let done = Cell::new(true);
                (driver.call)(world, owner, Call::RoutineStep(handle, index, functions.as_deref(), &done));
                let mut routines = world.resource_mut::<Routines>();
                let Some(running) = routines.find_mut(handle) else { return };
                if !done.get() {
                    return;
                }
                running.at = index + 1;
            }
        }
    }
}

impl RoutinesGroup<'_, '_> {
    /// Starts `routine` on this actor: `ctx.routines().start(Routine::new()
    /// .wait(2.0).then(Self::close))`. Its steps up to the first wait run in
    /// this actor's turn, after its timers and before its `on_tick`: the same
    /// frame if it's started from `on_begin`, `on_event` or a timer, the next
    /// frame if from `on_tick` or a step of a routine. Gives its handle, for [`RoutinesGroup::cancel`];
    /// none if it has no steps or this actor isn't of class `T`. Unreal: calling
    /// a latent function (`Delay`); Unity: `MonoBehaviour.StartCoroutine`.
    pub fn start<T: Actor>(self, routine: Routine<T>) -> RoutineHandle {
        let me = self.ctx.entity;
        if self.ctx.get::<T>(me).is_none() {
            let class = std::any::type_name::<T>();
            self.ctx.log().warning(&format!("routines: this actor isn't a {class}, so it has no such functions"));
            return RoutineHandle::NONE;
        }
        let kinds = routine.kinds();
        self.start_steps(kinds, Some(Arc::new(routine)))
    }

    /// Stops a routine: none of its steps run any more. Nothing if it's done,
    /// was cancelled or is none. Unity: `MonoBehaviour.StopCoroutine`; Unreal
    /// has none for one latent action (`RemoveActionsForObject` stops them all).
    pub fn cancel(self, handle: RoutineHandle) {
        let mut routines = self.ctx.ecs.resource_mut::<Routines>();
        let Some(at) = routines.list.iter().position(|r| r.handle == handle && !handle.is_none()) else { return };
        let timer = routines.list.remove(at).timer;
        drop(routines);
        if let Some(timer) = timer {
            self.ctx.timers().cancel(timer);
        }
    }

    /// Stops every routine of this actor. Unreal:
    /// `FLatentActionManager::RemoveActionsForObject`; Unity:
    /// `MonoBehaviour.StopAllCoroutines`.
    pub fn cancel_all(self) {
        let me = self.ctx.entity;
        let mine: Vec<RoutineHandle> =
            self.ctx.ecs.resource::<Routines>().list.iter().filter(|r| r.owner == me).map(|r| r.handle).collect();
        for handle in mine {
            self.ctx.routines().cancel(handle);
        }
    }

    /// Whether the routine still runs: false once its last step is done (true
    /// while that step runs) or it was cancelled. Unreal:
    /// `FLatentActionManager::FindExistingAction`; Unity has none.
    pub fn is_active(self, handle: RoutineHandle) -> bool {
        self.ctx.ecs.resource::<Routines>().list.iter().any(|r| r.handle == handle && !handle.is_none())
    }

    /// A routine for this actor with `steps`, calling `functions` (a Rust
    /// class's [`Routine`]) or the class's `on_routine_step` (C++, with `None`).
    pub(crate) fn start_steps(self, steps: Vec<StepKind>, functions: Option<Callback>) -> RoutineHandle {
        if steps.is_empty() {
            return RoutineHandle::NONE;
        }
        let owner = self.ctx.entity;
        let mut routines = self.ctx.ecs.resource_mut::<Routines>();
        let handle = RoutineHandle(routines.next);
        routines.next += 1;
        routines.list.push(Running { handle, owner, steps, at: 0, timer: None, over: false, functions });
        // A first wait counts from now, as `timers.after` would.
        start_wait(self.ctx.ecs, owner, handle);
        handle
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::{
        actor::{send_event, ActorAppExt, ActorData, ClassFields},
        level::{spawn_object, LevelObjectData, ObjectKind},
        testing::{run, stop, test_app},
    };

    /// Starts routines when it begins and writes down what their steps did.
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    struct Stage {
        #[serde(skip)]
        said: Vec<String>,
        #[serde(skip)]
        door_open: bool,
        #[serde(skip)]
        asks: u32,
        #[serde(skip)]
        show: RoutineHandle,
        #[serde(skip)]
        never: RoutineHandle,
    }

    impl Actor for Stage {
        const TICKS: bool = false;
        fn on_begin(&mut self, ctx: &mut ActorContext) {
            self.show = ctx.routines().start(
                Routine::new()
                    .then(Stage::lights_off)
                    .wait(0.5)
                    .then(Stage::scream)
                    .wait_until(Stage::is_door_open)
                    .then(Stage::slam)
                    .wait_for_event("go")
                    .then(Stage::bow),
            );
            assert!(ctx.routines().is_active(self.show));
            self.never = ctx.routines().start(Routine::new().wait(0.2).then(Stage::never_said));
            ctx.routines().cancel(self.never);
            assert!(!ctx.routines().is_active(self.never));
            assert!(ctx.routines().start(Routine::<Stage>::new()).is_none(), "no steps");
            assert!(ctx.routines().start(Routine::new().then(Other::nothing)).is_none(), "not an Other");
            assert!(!ctx.routines().is_active(RoutineHandle::NONE));
        }
        fn on_event(&mut self, _: &mut ActorContext, name: &str, _: Entity) {
            self.said.push(format!("event {name}"));
        }
    }

    impl Stage {
        fn say(&mut self, ctx: &mut ActorContext, what: &str) {
            self.said.push(format!("{what} at {:.2}", ctx.world().time_seconds()));
        }
        fn lights_off(&mut self, ctx: &mut ActorContext) {
            assert!(ctx.routines().is_active(self.show));
            self.say(ctx, "lights off");
        }
        fn scream(&mut self, ctx: &mut ActorContext) {
            self.say(ctx, "scream");
        }
        fn is_door_open(&mut self, _: &mut ActorContext) -> bool {
            self.asks += 1;
            self.door_open
        }
        fn slam(&mut self, ctx: &mut ActorContext) {
            self.say(ctx, "slam");
        }
        fn bow(&mut self, ctx: &mut ActorContext) {
            assert!(ctx.routines().is_active(self.show), "active while its last step runs");
            self.say(ctx, "bow");
        }
        fn never_said(&mut self, ctx: &mut ActorContext) {
            self.say(ctx, "cancelled, yet called");
        }
    }

    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    struct Other;

    impl Actor for Other {
        const TICKS: bool = false;
    }

    impl Other {
        fn nothing(&mut self, _: &mut ActorContext) {}
    }

    fn app() -> (App, Entity) {
        let mut app = test_app(60.0);
        app.add_actor::<Stage>().add_actor::<Other>();
        let data = LevelObjectData::new("Stage", Transform::IDENTITY, ObjectKind::Empty).with_actor(ActorData::new("Stage"));
        let stage = spawn_object(app.world_mut(), &data);
        (app, stage)
    }

    fn stage(app: &mut App, e: Entity) -> Mut<'_, Stage> {
        app.world_mut().get_mut::<Stage>(e).unwrap()
    }

    fn said(app: &mut App, e: Entity) -> Vec<String> {
        stage(app, e).said.iter().map(|s| s.split(" at ").next().unwrap().to_owned()).collect()
    }

    #[test]
    fn routines_call_wait_and_go_on_in_order() {
        let (mut app, e) = app();
        run(&mut app, 0.1);
        assert_eq!(said(&mut app, e), ["lights off"], "at once, then waits");
        let begun: f32 = stage(&mut app, e).said[0].rsplit(" at ").next().unwrap().parse().unwrap();
        run(&mut app, 0.6);
        assert_eq!(said(&mut app, e), ["lights off", "scream"]);
        let at: f32 = stage(&mut app, e).said[1].rsplit(" at ").next().unwrap().parse().unwrap();
        assert!((0.5..0.55).contains(&(at - begun)), "half a second later: {begun} -> {at}");

        // Asked once a frame until the door is open. "go" arriving now, before
        // it waits for "go", doesn't count.
        let asks = stage(&mut app, e).asks;
        send_event(app.world_mut(), e, "go");
        run(&mut app, 0.5);
        assert!(stage(&mut app, e).asks >= asks + 25, "asked every frame");
        stage(&mut app, e).door_open = true;
        run(&mut app, 0.05);
        assert_eq!(said(&mut app, e), ["lights off", "scream", "event go", "slam"]);
        let asks = stage(&mut app, e).asks;
        run(&mut app, 0.2);
        assert_eq!(stage(&mut app, e).asks, asks, "not asked once it went on");
        assert_eq!(said(&mut app, e), ["lights off", "scream", "event go", "slam"], "the early go didn't count");

        // Another event doesn't count; "go" arriving while it waits does.
        send_event(app.world_mut(), e, "other");
        run(&mut app, 0.1);
        assert_eq!(said(&mut app, e), ["lights off", "scream", "event go", "slam", "event other"]);
        send_event(app.world_mut(), e, "go");
        run(&mut app, 0.1);
        assert_eq!(said(&mut app, e), ["lights off", "scream", "event go", "slam", "event other", "event go", "bow"]);
        assert!(app.world().resource::<Routines>().list.is_empty(), "done");
        assert!(app.world().resource::<super::super::timers::Timers>().is_empty());
    }

    /// Starts a routine waiting for "again" from `on_event("again")`, and waits
    /// 0 seconds with a routine and a timer.
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    struct Echo {
        #[serde(skip)]
        begun: f32,
        #[serde(skip)]
        timer_at: Option<f32>,
        #[serde(skip)]
        routine_at: Option<f32>,
        #[serde(skip)]
        encores: u32,
    }

    impl Actor for Echo {
        const TICKS: bool = false;
        fn on_begin(&mut self, ctx: &mut ActorContext) {
            self.begun = ctx.world().time_seconds();
            ctx.routines().start(Routine::new().wait(0.0).then(Echo::routine_zero));
            ctx.timers().after(0.0, Echo::timer_zero);
        }
        fn on_event(&mut self, ctx: &mut ActorContext, name: &str, _: Entity) {
            if name == "again" && self.encores == 0 {
                ctx.routines().start(Routine::new().wait_for_event("again").then(Echo::encore));
            }
        }
    }

    impl Echo {
        fn routine_zero(&mut self, ctx: &mut ActorContext) {
            self.routine_at = Some(ctx.world().time_seconds());
        }
        fn timer_zero(&mut self, ctx: &mut ActorContext) {
            self.timer_at = Some(ctx.world().time_seconds());
        }
        fn encore(&mut self, _: &mut ActorContext) {
            self.encores += 1;
        }
    }

    #[test]
    fn a_routine_hears_only_events_arriving_while_it_waits_and_waits_zero_a_frame() {
        let mut app = test_app(60.0);
        app.add_actor::<Echo>();
        let data = LevelObjectData::new("Echo", Transform::IDENTITY, ObjectKind::Empty).with_actor(ActorData::new("Echo"));
        let e = spawn_object(app.world_mut(), &data);
        run(&mut app, 0.1);
        let echo = app.world().get::<Echo>(e).unwrap();
        let (Some(timer), Some(routine)) = (echo.timer_at, echo.routine_at) else { panic!("both ran") };
        assert_eq!(timer, routine, "wait(0) is timers.after(0)");
        assert!(routine > echo.begun, "the next frame: {} -> {routine}", echo.begun);

        // The "again" that started the routine isn't the one it waits for.
        send_event(app.world_mut(), e, "again");
        run(&mut app, 0.2);
        assert_eq!(app.world().get::<Echo>(e).unwrap().encores, 0);
        send_event(app.world_mut(), e, "again");
        run(&mut app, 0.1);
        assert_eq!(app.world().get::<Echo>(e).unwrap().encores, 1);
    }

    #[test]
    fn routines_go_on_stop_and_with_their_actor() {
        let (mut app, e) = app();
        run(&mut app, 0.1);
        assert_eq!(app.world().resource::<Routines>().list.len(), 1);
        stop(&mut app);
        assert!(app.world().resource::<Routines>().list.is_empty(), "cleared on Stop");

        // Played again: a new routine with a new handle.
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        run(&mut app, 0.1);
        let handles: Vec<u64> = app.world().resource::<Routines>().list.iter().map(|r| r.handle.0).collect();
        assert!(handles.len() == 1 && handles[0] > 2, "{handles:?}");

        // Removed by another actor: its routines go with it (Unreal: latent
        // actions of a destroyed object are dropped).
        let other = spawn_object(app.world_mut(), &LevelObjectData::new("o", Transform::IDENTITY, ObjectKind::Empty));
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: other };
        ctx.world().despawn(e);
        assert!(app.world().resource::<Routines>().list.is_empty());
        assert!(app.world().resource::<super::super::timers::Timers>().is_empty(), "with its wait's timer");
        run(&mut app, 1.0);
        stop(&mut app);
    }

    #[test]
    fn cancel_all_stops_every_routine_of_the_actor() {
        let (mut app, e) = app();
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: e };
        ctx.routines().cancel_all();
        assert!(app.world().resource::<Routines>().list.is_empty());
        assert!(app.world().resource::<super::super::timers::Timers>().is_empty(), "its wait's timer too");
        run(&mut app, 1.0);
        assert_eq!(said(&mut app, e), ["lights off"]);
    }
}
