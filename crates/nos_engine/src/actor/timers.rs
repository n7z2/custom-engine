//! Timers: one of an actor's own functions called once after some seconds, or
//! again and again, like Unreal's `FTimerManager` (`GetWorldTimerManager()`).
//! Guide: `docs/manual/ActorContext.md`, "timers".
//!
//! A timer belongs to the actor that set it and calls back into it. Like
//! Unreal's `AActor::EndPlay` clearing the actor's timers, they're gone when the
//! actor ends (removed, or play stops).

use std::{any::Any, sync::Arc};

use bevy::prelude::*;

use super::{group::TimersGroup, Actor, ActorContext, PlaySet, StopSet};
use crate::{pause::{not_paused, GamePause}, EngineMode};

pub(super) fn build(app: &mut App) {
    app.init_resource::<Timers>()
        .add_systems(Update, count_down.in_set(PlaySet::Begin))
        .add_systems(OnExit(EngineMode::Playing), clear_all.in_set(StopSet::Cleanup));
}

/// Which timer: what `timers.after` and `timers.every` give, for
/// `timers.cancel`. The default is none. Unreal: `FTimerHandle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TimerHandle(pub(crate) u64);

impl TimerHandle {
    /// No timer: what a timer that couldn't be set gives.
    pub const NONE: TimerHandle = TimerHandle(0);

    /// True if this names no timer (it was never set, or couldn't be).
    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}

/// A function of class `T` that a timer calls: `Self::fire` for
/// `fn fire(&mut self, ctx: &mut ActorContext)`.
pub type TimerFunction<T> = for<'a, 'b, 'w> fn(&'a mut T, &'b mut ActorContext<'w>);

/// What a timer calls: a Rust class's function (`TimerFunction<T>`), or nothing
/// for a C++ class, whose header keeps the function and is told the handle.
pub(crate) type Callback = Arc<dyn Any + Send + Sync>;

struct Timer {
    handle: TimerHandle,
    owner: Entity,
    /// Seconds until it's called.
    left: f32,
    /// Seconds between calls, for a timer that repeats.
    every: Option<f32>,
    /// Ran out this frame.
    due: bool,
    callback: Option<Callback>,
}

/// Every timer set while playing.
#[derive(Resource)]
pub(crate) struct Timers {
    /// The next handle. Never reset, so an old handle never names a new timer.
    next: u64,
    list: Vec<Timer>,
}

impl Default for Timers {
    fn default() -> Self {
        Self { next: 1, list: Vec::new() }
    }
}

impl Timers {
    fn find(&self, handle: TimerHandle) -> Option<&Timer> {
        self.list.iter().find(|t| t.handle == handle && !handle.is_none())
    }

    /// The timers of `owner` that ran out this frame, in the order they were set.
    pub(crate) fn due_for(&self, owner: Entity) -> Vec<TimerHandle> {
        self.list.iter().filter(|t| t.owner == owner && t.due).map(|t| t.handle).collect()
    }

    /// About to call a timer that ran out: a repeating one starts again, a
    /// one-off one is gone (so it isn't active while it runs). Gives what to
    /// call, or nothing if it was cancelled meanwhile.
    pub(crate) fn start_call(&mut self, handle: TimerHandle) -> Option<Option<Callback>> {
        let at = self.list.iter().position(|t| t.handle == handle && t.due)?;
        let timer = &mut self.list[at];
        match timer.every {
            Some(every) => {
                timer.due = false;
                // Keeps time with the clock; at most one call a frame.
                timer.left = (timer.left + every).max(0.0);
                Some(timer.callback.clone())
            }
            None => Some(self.list.remove(at).callback),
        }
    }

    /// Every timer of an actor gone: it was removed or ended.
    pub(crate) fn clear_for(&mut self, owner: Entity) {
        self.list.retain(|t| t.owner != owner);
    }

    /// No timer is set (for tests).
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

/// None runs out while the game is paused, not even one set then for the next
/// frame (Unreal: the timer manager isn't ticked then).
fn count_down(time: Res<Time>, pause: Option<Res<GamePause>>, mut timers: ResMut<Timers>) {
    let dt = time.delta_secs();
    let goes_on = not_paused(pause);
    for timer in &mut timers.list {
        timer.left -= dt;
        timer.due = goes_on && timer.left <= 0.0;
    }
}

fn clear_all(mut timers: ResMut<Timers>) {
    timers.list.clear();
}

impl TimersGroup<'_, '_> {
    /// Calls `function` of this actor once, `seconds` from now (0 or less: next
    /// frame): `ctx.timers().after(2.0, Self::close)`. Gives its handle, for
    /// [`TimersGroup::cancel`]; none if this actor isn't of class `T`. Unreal:
    /// `FTimerManager::SetTimer` without looping.
    pub fn after<T: Actor>(self, seconds: f32, function: TimerFunction<T>) -> TimerHandle {
        self.set_for::<T>(seconds, false, function)
    }

    /// Calls `function` of this actor every `seconds`, the first time `seconds`
    /// from now, until cancelled; at most once a frame. Gives none for 0 seconds
    /// or less, as `on_tick` is for every frame. Unreal: `FTimerManager::SetTimer`
    /// with `bLoop`.
    pub fn every<T: Actor>(self, seconds: f32, function: TimerFunction<T>) -> TimerHandle {
        self.set_for::<T>(seconds, true, function)
    }

    /// Stops a timer: it won't be called (again). Nothing if it already ran
    /// out, was cancelled or is none. Unreal: `FTimerManager::ClearTimer`.
    pub fn cancel(self, handle: TimerHandle) {
        self.ctx.ecs.resource_mut::<Timers>().list.retain(|t| t.handle != handle);
    }

    /// Whether the timer will still be called: false once a one-off timer was
    /// called or any was cancelled. Unreal: `FTimerManager::IsTimerActive`.
    pub fn is_active(self, handle: TimerHandle) -> bool {
        self.ctx.ecs.resource::<Timers>().find(handle).is_some()
    }

    /// Seconds until the timer is called next; nothing if it isn't active.
    /// Unreal: `FTimerManager::GetTimerRemaining` (-1 there for none).
    pub fn remaining(self, handle: TimerHandle) -> Option<f32> {
        self.ctx.ecs.resource::<Timers>().find(handle).map(|t| t.left.max(0.0))
    }

    fn set_for<T: Actor>(self, seconds: f32, repeat: bool, function: TimerFunction<T>) -> TimerHandle {
        let me = self.ctx.entity;
        if self.ctx.get::<T>(me).is_none() {
            let class = std::any::type_name::<T>();
            self.ctx.log().warning(&format!("timers: this actor isn't a {class}, so it has no such function"));
            return TimerHandle::NONE;
        }
        self.set(seconds, repeat, Some(Arc::new(function)))
    }

    /// A timer for this actor, calling `callback` (Rust) or the class's
    /// `on_timer` (C++, with `None`).
    pub(crate) fn set(self, seconds: f32, repeat: bool, callback: Option<Callback>) -> TimerHandle {
        let owner = self.ctx.entity;
        if seconds.is_nan() || (repeat && seconds <= 0.0) {
            return TimerHandle::NONE;
        }
        let mut timers = self.ctx.ecs.resource_mut::<Timers>();
        let handle = TimerHandle(timers.next);
        timers.next += 1;
        let left = seconds.max(0.0);
        let every = repeat.then_some(left);
        timers.list.push(Timer { handle, owner, left, every, due: false, callback });
        handle
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;
    use crate::{
        actor::{ActorAppExt, ActorData, ClassFields},
        level::{spawn_object, LevelObjectData, ObjectKind},
        testing::{run, stop, test_app},
    };

    /// Sets timers when it begins and writes down when they call it.
    #[derive(Component, Default, Serialize, Deserialize, ClassFields)]
    #[serde(default)]
    struct Clock {
        #[serde(skip)]
        beats: u32,
        #[serde(skip)]
        beat: TimerHandle,
        #[serde(skip)]
        rings: Vec<String>,
    }

    impl Actor for Clock {
        const TICKS: bool = false;
        fn on_begin(&mut self, ctx: &mut ActorContext) {
            ctx.timers().after(0.5, Clock::ring);
            let never = ctx.timers().after(0.2, Clock::ring_never);
            assert!(ctx.timers().is_active(never));
            ctx.timers().cancel(never);
            assert!(!ctx.timers().is_active(never) && ctx.timers().remaining(never).is_none());
            self.beat = ctx.timers().every(0.25, Clock::tick_tock);
            assert_eq!(ctx.timers().remaining(self.beat), Some(0.25));
            assert!(ctx.timers().every(0.0, Clock::ring_never).is_none(), "every frame is on_tick's job");
            assert!(ctx.timers().after(1.0, Other::nothing).is_none(), "not an Other");
        }
    }

    impl Clock {
        fn ring(&mut self, ctx: &mut ActorContext) {
            self.rings.push(format!("ring at {:.2}", ctx.world().time_seconds()));
        }
        fn ring_never(&mut self, _: &mut ActorContext) {
            self.rings.push("cancelled, yet called".into());
        }
        fn tick_tock(&mut self, ctx: &mut ActorContext) {
            self.beats += 1;
            assert!(ctx.timers().is_active(self.beat), "a repeating one stays active");
            if self.beats == 3 {
                ctx.timers().cancel(self.beat); // from inside its own call
            }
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
        app.add_actor::<Clock>().add_actor::<Other>();
        let data = LevelObjectData::new("Clock", Transform::IDENTITY, ObjectKind::Empty).with_actor(ActorData::new("Clock"));
        let clock = spawn_object(app.world_mut(), &data);
        (app, clock)
    }

    fn clock(app: &App, e: Entity) -> &Clock {
        app.world().get::<Clock>(e).unwrap()
    }

    #[test]
    fn timers_call_once_or_again_until_cancelled() {
        let (mut app, e) = app();
        run(&mut app, 0.4);
        assert!(clock(&app, e).rings.is_empty(), "not yet; the cancelled one never");
        assert_eq!(clock(&app, e).beats, 1);
        run(&mut app, 0.2);
        assert_eq!(clock(&app, e).rings.len(), 1, "{:?}", clock(&app, e).rings);
        let at: f32 = clock(&app, e).rings[0].trim_start_matches("ring at ").parse().unwrap();
        assert!((0.5..0.55).contains(&at), "after half a second: {at}");
        run(&mut app, 1.0);
        assert_eq!(clock(&app, e).beats, 3, "cancelled at the third");
        assert_eq!(clock(&app, e).rings.len(), 1, "once");
        assert!(app.world().resource::<Timers>().list.is_empty());
    }

    #[test]
    fn timers_go_on_stop_and_with_their_actor() {
        let (mut app, e) = app();
        run(&mut app, 0.1);
        assert_eq!(app.world().resource::<Timers>().list.len(), 2);
        stop(&mut app);
        assert!(app.world().resource::<Timers>().list.is_empty(), "cleared on Stop");

        // Played again: only the new play's timers, with new handles.
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        run(&mut app, 0.1);
        let handles: Vec<u64> = app.world().resource::<Timers>().list.iter().map(|t| t.handle.0).collect();
        assert!(handles.len() == 2 && handles.iter().all(|h| *h > 3), "{handles:?}");

        // Removed by another actor: its timers go with it (Unreal's EndPlay).
        let other = spawn_object(app.world_mut(), &LevelObjectData::new("o", Transform::IDENTITY, ObjectKind::Empty));
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: other };
        ctx.world().despawn(e);
        assert!(app.world().resource::<Timers>().list.is_empty());
        run(&mut app, 1.0);
        stop(&mut app);
    }
}
