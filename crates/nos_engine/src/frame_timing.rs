//! How long each frame takes, and what in it: the engine's own measure until the
//! editor's profiler (roadmap item 45). Unreal: `stat unit`, its hitch log and
//! the CSV profiler (`-csvCaptureFrames`).
//!
//! * Every frame is timed whole and by schedule (First, PreUpdate, Update,
//!   PostUpdate, Last... in the order they run), with the render world's own
//!   time beside it ([`FrameTimes`]).
//! * A frame slower than [`FrameTimes::hitch`] is a **hitch**: written into the
//!   log with its schedules, and in a build with Bevy's tracing
//!   (`--features bevy/trace`) its slowest systems too.
//! * `--frame-times FILE` writes every frame's times to FILE (CSV, in
//!   milliseconds) as the program ends: the hidden runs that time the editor.
//!
//! Bevy's tracing also feeds Tracy (`--features bevy/trace_tracy`), for a look
//! at every system over time.

use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use bevy::{
    app::MainScheduleOrder,
    ecs::schedule::{ExecutorKind, InternedScheduleLabel, ScheduleLabel},
    log::{tracing_subscriber::{layer::Context, registry::LookupSpan, Layer}, BoxedLayer},
    prelude::*,
    render::{Render, RenderApp, RenderSet},
};
use tracing::{field::{Field, Visit}, span::{Attributes, Id}, Subscriber};

/// Times the frames ([`FrameTimes`]).
pub struct FrameTimingPlugin;

impl Plugin for FrameTimingPlugin {
    fn build(&self, app: &mut App) {
        let file = file_arg(&std::env::args().collect::<Vec<_>>());
        let mut times = FrameTimes::new();
        times.file = file;
        app.insert_resource(times).add_systems(Last, write_file_at_exit);
    }

    /// After every plugin has added its schedules: a mark before the first and
    /// after each.
    fn finish(&self, app: &mut App) {
        let labels = app.world().resource::<MainScheduleOrder>().labels.clone();
        let mut names = Vec::new();
        for (i, label) in labels.iter().enumerate() {
            names.push(schedule_name(*label));
            single_threaded(app, Mark(i + 1));
            app.add_systems(Mark(i + 1), move |mut times: ResMut<FrameTimes>| times.mark(i + 1));
            app.world_mut().resource_mut::<MainScheduleOrder>().insert_after(*label, Mark(i + 1));
        }
        single_threaded(app, Mark(0));
        app.add_systems(Mark(0), |mut times: ResMut<FrameTimes>| times.start_frame());
        app.world_mut().resource_mut::<MainScheduleOrder>().insert_before(labels[0], Mark(0));
        app.world_mut().resource_mut::<FrameTimes>().schedules = names;
        let clock = app.world().resource::<FrameTimes>().render.clone();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            let (start, end) = (clock.clone(), clock);
            let render = render.add_systems(Render, (move || start.start()).before(RenderSet::ExtractCommands));
            render.add_systems(Render, (move || end.end()).after(RenderSet::PostCleanup));
        }
    }
}

/// A mark's one small system run where it is, not handed to other threads:
/// all the marks of a frame cost about 5 µs instead of 30 (`what_the_marks_cost`,
/// with Bevy's minimal plugins).
fn single_threaded(app: &mut App, mark: Mark) {
    app.edit_schedule(mark, |schedule| {
        schedule.set_executor_kind(ExecutorKind::SingleThreaded);
    });
}

/// A mark between two of the main schedules.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Mark(usize);

/// "Update" for `Update`.
fn schedule_name(label: InternedScheduleLabel) -> String {
    format!("{label:?}")
}

/// One frame: how long it took, and in what.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameTime {
    /// Counted from 1, the first frame the app runs.
    pub frame: u64,
    /// From the start of this frame to the start of the next.
    pub total: Duration,
    /// Each main schedule's time, in the order of [`FrameTimes::schedules`].
    pub schedules: Vec<Duration>,
    /// The render world's last frame (it draws the frame before, alongside).
    pub render: Duration,
    /// The slowest systems, slowest first: only in builds with Bevy's tracing.
    pub slowest_systems: Vec<(String, Duration)>,
}

impl FrameTime {
    /// What wasn't in a schedule: waiting for the render world and the window,
    /// handing the frame over to be drawn.
    pub fn other(&self) -> Duration {
        self.total.saturating_sub(self.schedules.iter().sum())
    }
}

/// The last frames' times ([`FrameTimingPlugin`]). Unreal: `stat unit`'s Frame,
/// Game and Draw, and the hitch log.
#[derive(Resource)]
pub struct FrameTimes {
    /// The main schedules' names, as [`FrameTime::schedules`] has them.
    pub schedules: Vec<String>,
    /// A frame that takes longer is a hitch, written into the log.
    pub hitch: Duration,
    /// The last frames, oldest first: [`FrameTimes::KEPT`] of them, or all with
    /// `--frame-times`.
    pub frames: VecDeque<FrameTime>,
    file: Option<PathBuf>,
    frame: u64,
    started: Option<Instant>,
    marks: Vec<Option<Instant>>,
    render: RenderClock,
}

impl Default for FrameTimes {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameTimes {
    fn new() -> Self {
        Self {
            schedules: Vec::new(),
            hitch: Duration::from_millis(100),
            frames: VecDeque::new(),
            file: None,
            frame: 0,
            started: None,
            marks: Vec::new(),
            render: RenderClock::default(),
        }
    }
}

impl FrameTimes {
    /// How many frames are kept without `--frame-times`: ten seconds at 60.
    pub const KEPT: usize = 600;

    /// The last whole frame.
    pub fn last(&self) -> Option<&FrameTime> {
        self.frames.back()
    }

    /// The slowest of the last whole frames.
    pub fn worst(&self) -> Option<&FrameTime> {
        self.frames.iter().max_by_key(|f| f.total)
    }

    fn start_frame(&mut self) {
        let now = Instant::now();
        if let Some(started) = self.started {
            let mut frame = FrameTime { frame: self.frame, total: now - started, render: self.render.last(), ..default() };
            let mut before = started;
            for mark in &self.marks[1..] {
                let at = mark.unwrap_or(before);
                frame.schedules.push(at.saturating_duration_since(before));
                before = at;
            }
            frame.slowest_systems = take_system_times(5);
            if frame.total > self.hitch {
                warn!("Hitch: {}", frame.describe(&self.schedules));
            }
            self.frames.push_back(frame);
            if self.file.is_none() && self.frames.len() > Self::KEPT {
                self.frames.pop_front();
            }
        } else {
            take_system_times(0);
        }
        self.frame += 1;
        self.started = Some(now);
        self.marks = vec![None; self.schedules.len() + 1];
        self.marks[0] = Some(now);
    }

    fn mark(&mut self, i: usize) {
        if let Some(mark) = self.marks.get_mut(i) {
            *mark = Some(Instant::now());
        }
    }

    /// Every frame's times as CSV, in milliseconds: frame, total, each
    /// schedule, other, render, the slowest systems.
    pub fn csv(&self) -> String {
        let mut text = format!("frame,total,{},other,render,slowest systems\n", self.schedules.join(","));
        for frame in &self.frames {
            let ms = |d: &Duration| format!("{:.2}", d.as_secs_f64() * 1000.0);
            let schedules: Vec<String> = frame.schedules.iter().map(ms).collect();
            let systems: Vec<String> = frame.slowest_systems.iter().map(|(name, d)| format!("{name} {}", ms(d))).collect();
            text += &format!(
                "{},{},{},{},{},{}\n",
                frame.frame,
                ms(&frame.total),
                schedules.join(","),
                ms(&frame.other()),
                ms(&frame.render),
                systems.join("; ")
            );
        }
        text
    }
}

impl FrameTime {
    /// "frame 512 took 2310 ms: Update 2290, PostUpdate 12, ...", with the
    /// slowest systems when they're known.
    pub fn describe(&self, schedules: &[String]) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let mut parts: Vec<(String, Duration)> = schedules.iter().cloned().zip(self.schedules.iter().copied()).collect();
        parts.push(("other".into(), self.other()));
        parts.sort_by(|a, b| b.1.cmp(&a.1));
        let parts: Vec<String> = parts.iter().filter(|(_, d)| ms(*d) >= 0.5).map(|(name, d)| format!("{name} {:.0}", ms(*d))).collect();
        let mut text = format!("frame {} took {:.0} ms: {}; render {:.0}", self.frame, ms(self.total), parts.join(", "), ms(self.render));
        if !self.slowest_systems.is_empty() {
            let systems: Vec<String> = self.slowest_systems.iter().map(|(name, d)| format!("{name} {:.1}", ms(*d))).collect();
            text += &format!("; slowest systems: {}", systems.join(", "));
        }
        text
    }
}

/// `--frame-times FILE`.
fn file_arg(args: &[String]) -> Option<PathBuf> {
    args.iter().position(|a| a == "--frame-times").and_then(|i| args.get(i + 1)).map(PathBuf::from)
}

fn write_file_at_exit(mut exits: EventReader<AppExit>, mut times: ResMut<FrameTimes>) {
    if exits.read().last().is_some() {
        times.write_file();
    }
}

impl FrameTimes {
    /// To `--frame-times`' file, once.
    fn write_file(&mut self) {
        if let Some(file) = self.file.take() {
            write(&file, &self.csv());
        }
    }
}

/// An exit that came after [`write_file_at_exit`] looked, in the frame's last
/// moments.
impl Drop for FrameTimes {
    fn drop(&mut self) {
        self.write_file();
    }
}

fn write(file: &Path, text: &str) {
    if let Some(folder) = file.parent().filter(|f| !f.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(folder);
    }
    match std::fs::write(file, text) {
        Ok(()) => info!("Frame times written to {}", file.display()),
        Err(e) => warn!("Couldn't write the frame times to {}: {e}", file.display()),
    }
}

/// The render world's frame, from its first set to after its last.
#[derive(Clone, Default)]
struct RenderClock(Arc<Mutex<(Option<Instant>, Duration)>>);

impl RenderClock {
    fn start(&self) {
        if let Ok(mut clock) = self.0.lock() {
            clock.0 = Some(Instant::now());
        }
    }

    fn end(&self) {
        if let Ok(mut clock) = self.0.lock() {
            if let Some(started) = clock.0.take() {
                clock.1 = started.elapsed();
            }
        }
    }

    fn last(&self) -> Duration {
        self.0.lock().map_or(Duration::ZERO, |clock| clock.1)
    }
}

/// Time spent in each system since last taken, from Bevy's tracing spans.
static SYSTEM_TIMES: Mutex<Option<HashMap<Arc<str>, Duration>>> = Mutex::new(None);

/// The `n` systems that took longest since last called, and starts again.
fn take_system_times(n: usize) -> Vec<(String, Duration)> {
    let Ok(mut times) = SYSTEM_TIMES.lock() else { return Vec::new() };
    let Some(times) = times.as_mut().filter(|t| !t.is_empty()) else { return Vec::new() };
    let mut all: Vec<(String, Duration)> = times.drain().map(|(name, d)| (name.to_string(), d)).collect();
    all.sort_by(|a, b| b.1.cmp(&a.1));
    all.truncate(n);
    all
}

/// For [`bevy::log::LogPlugin::custom_layer`]: adds up how long each system
/// runs, from the spans Bevy makes around them in builds with its tracing
/// (`--features bevy/trace`); without, there are none and it does nothing.
pub fn system_times_layer(_app: &mut App) -> Option<BoxedLayer> {
    Some(Box::new(SystemSpans))
}

struct SystemSpans;

/// A system's name and when it was entered, kept on its span.
struct Entered(Arc<str>, Option<Instant>);

struct NameField(Option<String>);

impl Visit for NameField {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "name" {
            self.0 = Some(value.to_owned());
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "name" {
            self.0 = Some(format!("{value:?}").trim_matches('"').to_owned());
        }
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for SystemSpans {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        if attributes.metadata().name() != "system" {
            return;
        }
        let mut name = NameField(None);
        attributes.record(&mut name);
        if let (Some(name), Some(span)) = (name.0, ctx.span(id)) {
            span.extensions_mut().insert(Entered(name.into(), None));
        }
    }

    fn on_enter(&self, id: &Id, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(id) {
            if let Some(entered) = span.extensions_mut().get_mut::<Entered>() {
                entered.1 = Some(Instant::now());
            }
        }
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(id) else { return };
        let mut extensions = span.extensions_mut();
        let Some(Entered(name, Some(at))) = extensions.get_mut::<Entered>().map(|e| Entered(e.0.clone(), e.1.take())) else {
            return;
        };
        if let Ok(mut times) = SYSTEM_TIMES.lock() {
            *times.get_or_insert_with(HashMap::new).entry(name).or_default() += at.elapsed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(FrameTimingPlugin);
        app.finish();
        app
    }

    #[test]
    fn each_frame_is_timed_by_schedule() {
        let mut app = app();
        app.add_systems(Update, || std::thread::sleep(Duration::from_millis(30)));
        for _ in 0..3 {
            app.update();
        }
        let times = app.world().resource::<FrameTimes>();
        assert_eq!(times.frames.len(), 2, "the third is still going");
        let update = times.schedules.iter().position(|s| s == "Update").unwrap();
        let first = times.schedules.iter().position(|s| s == "First").unwrap();
        let frame = times.last().unwrap();
        assert!(frame.schedules[update] >= Duration::from_millis(30), "{frame:?}");
        assert!(frame.schedules[first] < Duration::from_millis(30), "{frame:?}");
        assert!(frame.total >= frame.schedules[update], "{frame:?}");
        assert_eq!(frame.frame, 2);
    }

    #[test]
    fn a_slow_frame_is_a_hitch_and_the_csv_has_every_frame() {
        let mut app = app();
        app.world_mut().resource_mut::<FrameTimes>().hitch = Duration::from_millis(20);
        app.add_systems(PostUpdate, |mut n: Local<u32>| {
            *n += 1;
            if *n == 2 {
                std::thread::sleep(Duration::from_millis(40));
            }
        });
        for _ in 0..4 {
            app.update();
        }
        let times = app.world().resource::<FrameTimes>();
        let worst = times.worst().unwrap();
        assert_eq!(worst.frame, 2);
        let said = worst.describe(&times.schedules);
        assert!(said.starts_with("frame 2 took "), "{said}");
        assert!(said.contains(": PostUpdate 4"), "the slowest first: {said}");
        let csv = times.csv();
        assert!(csv.starts_with("frame,total,First,PreUpdate,"), "{csv}");
        assert_eq!(csv.lines().count(), 1 + 3);
    }

    #[test]
    fn marks_cost_next_to_nothing() {
        let app = app();
        let order = &app.world().resource::<MainScheduleOrder>().labels;
        let marks: Vec<_> = order.iter().filter(|l| format!("{l:?}").starts_with("Mark(")).collect();
        assert_eq!(marks.len(), app.world().resource::<FrameTimes>().schedules.len() + 1);
        let schedules = app.world().resource::<Schedules>();
        for mark in marks {
            assert_eq!(schedules.get(*mark).unwrap().get_executor_kind(), ExecutorKind::SingleThreaded, "{mark:?}");
        }
    }

    #[test]
    #[ignore = "a measurement, not a check: cargo test -- --ignored --nocapture"]
    fn what_the_marks_cost() {
        let frames = 20_000;
        let time = |timed: bool| {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins);
            if timed {
                app.add_plugins(FrameTimingPlugin);
            }
            app.finish();
            let start = Instant::now();
            for _ in 0..frames {
                app.update();
            }
            start.elapsed().as_secs_f64() * 1e6 / frames as f64
        };
        let (without, with) = (time(false), time(true));
        println!("a frame: {without:.2} µs without the marks, {with:.2} µs with ({:.2} µs more)", with - without);
    }

    #[test]
    fn frames_are_written_only_when_asked() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(file_arg(&args(&["editor", "--frame-times", "out/t.csv"])), Some(PathBuf::from("out/t.csv")));
        assert_eq!(file_arg(&args(&["editor", "--screenshot", "a.png"])), None);
    }
}
