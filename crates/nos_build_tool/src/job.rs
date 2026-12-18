//! A build running in the background (Unreal: Live Coding's compile, or the
//! editor running UnrealBuildTool): its steps run one after the other, each a
//! program (CMake), what they say comes line by line as it's said, and it can
//! be cancelled, which stops the programs it started and only those (on
//! Windows a job object holds them: the compiler and linker CMake starts go
//! with it).
//!
//! ```ignore
//! let mut job = BuildJob::start(build.steps(&cmake));
//! // each frame:
//! for event in job.poll() { /* BuildEvent::Line, Step, Finished */ }
//! ```

use std::{
    io::{BufRead, BufReader, Read},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

/// How long the output of a step that ended is still read: a program it
/// started that's still running (Visual C++'s PDB server) may keep it open.
const DRAIN: Duration = Duration::from_secs(2);

/// One program a build runs, and what it's called in what's said about it.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildStep {
    /// What it does, said if it fails: "set up", "build".
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// What a running build says.
#[derive(Clone, Debug, PartialEq)]
pub enum BuildEvent {
    /// A step starts (its name).
    Step(String),
    /// A line of what its program said (its output and its errors, as each comes).
    Line(String),
    /// It's over: the last event.
    Finished(BuildEnd),
}

/// How a build ended.
#[derive(Clone, Debug, PartialEq)]
pub enum BuildEnd {
    Succeeded,
    /// A step failed: why, in words.
    Failed(String),
    /// [`BuildJob::cancel`] stopped it.
    Cancelled,
}

/// A build running in a thread of its own. Dropping it cancels it. It can be
/// kept anywhere (it's `Send` and `Sync`: an app's resource).
pub struct BuildJob {
    /// In a mutex only so the job can be shared; it's only taken by `&mut self`.
    events: Mutex<Receiver<BuildEvent>>,
    group: Arc<Group>,
    finished: bool,
}

impl BuildJob {
    /// Starts `steps` in the background, one after the other until one fails.
    pub fn start(steps: Vec<BuildStep>) -> Self {
        let (sender, events) = mpsc::channel();
        let group = Arc::new(Group::new());
        let running = group.clone();
        thread::Builder::new()
            .name("nos build".into())
            .spawn(move || {
                let end = run_steps(&steps, &running, &sender);
                let _ = sender.send(BuildEvent::Finished(end));
            })
            .expect("a thread can be started");
        Self { events: Mutex::new(events), group, finished: false }
    }

    /// What it has said since the last poll, without waiting.
    pub fn poll(&mut self) -> Vec<BuildEvent> {
        let said: Vec<BuildEvent> = self.receiver().try_iter().collect();
        self.note_end(&said);
        said
    }

    /// What it says until it ends, or until `timeout` has passed.
    pub fn wait(&mut self, timeout: Duration) -> Vec<BuildEvent> {
        let until = Instant::now() + timeout;
        let mut said = Vec::new();
        while !self.finished {
            let left = until.saturating_duration_since(Instant::now());
            let got = self.receiver().recv_timeout(left);
            match got {
                Ok(event) => {
                    self.note_end(std::slice::from_ref(&event));
                    said.push(event);
                }
                Err(_) => break,
            }
        }
        said
    }

    fn receiver(&mut self) -> &Receiver<BuildEvent> {
        self.events.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn note_end(&mut self, said: &[BuildEvent]) {
        if said.iter().any(|e| matches!(e, BuildEvent::Finished(_))) {
            self.finished = true;
        }
    }

    /// Whether its last event ([`BuildEvent::Finished`]) has been given.
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Stops it: the program running now and every program it started, no
    /// others; no further step starts. It ends with [`BuildEnd::Cancelled`].
    pub fn cancel(&self) {
        self.group.stop();
    }
}

impl Drop for BuildJob {
    fn drop(&mut self) {
        if !self.finished {
            self.group.stop();
        }
    }
}

fn run_steps(steps: &[BuildStep], group: &Group, sender: &Sender<BuildEvent>) -> BuildEnd {
    for step in steps {
        let _ = sender.send(BuildEvent::Step(step.name.clone()));
        let mut command = Command::new(&step.program);
        command.args(&step.args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: the compiler never opens a console window.
            command.creation_flags(0x0800_0000);
        }
        let mut child = match group.spawn(&mut command) {
            Ok(Some(child)) => child,
            Ok(None) => return BuildEnd::Cancelled,
            Err(e) => return BuildEnd::Failed(format!("couldn't run {} ({}): {e}", program_name(step), step.program.display())),
        };
        let (done, drained) = mpsc::channel();
        let readers = [child.stdout.take().map(|o| Box::new(o) as Box<dyn Read + Send>), child.stderr.take().map(|e| Box::new(e) as _)];
        let mut reading = 0;
        for reader in readers.into_iter().flatten() {
            reading += 1;
            let (lines, done) = (sender.clone(), done.clone());
            thread::spawn(move || {
                read_lines(reader, &lines);
                let _ = done.send(());
            });
        }
        let status = child.wait();
        group.ended(&child);
        let until = Instant::now() + DRAIN;
        for _ in 0..reading {
            match drained.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
        if group.stopped() {
            return BuildEnd::Cancelled;
        }
        match status {
            Ok(status) if status.success() => {}
            Ok(status) => {
                let code = status.code().map_or_else(|| "it was stopped".to_string(), |c| format!("exit code {c}"));
                return BuildEnd::Failed(format!("{} couldn't {} the game's C++ ({code})", program_name(step), step.name));
            }
            Err(e) => return BuildEnd::Failed(format!("{} couldn't {} the game's C++: {e}", program_name(step), step.name)),
        }
    }
    BuildEnd::Succeeded
}

/// "CMake" for cmake.exe: a program's name as it's said.
fn program_name(step: &BuildStep) -> String {
    let stem = step.program.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.eq_ignore_ascii_case("cmake") { "CMake".to_string() } else { stem }
}

/// Sends each line `reader` gives (any bytes: a compiler may not write UTF-8).
fn read_lines(reader: Box<dyn Read + Send>, lines: &Sender<BuildEvent>) {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string();
                if lines.send(BuildEvent::Line(text)).is_err() {
                    return;
                }
            }
        }
    }
}

/// The programs a build started, to be stopped together: a Windows job object
/// (each program CMake starts is in it too); elsewhere the program running now.
struct Group {
    state: Mutex<GroupState>,
}

struct GroupState {
    stopped: bool,
    /// The job object's handle (Windows).
    #[cfg(windows)]
    job: usize,
    /// The program running now (elsewhere).
    #[cfg(not(windows))]
    running: Option<u32>,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateJobObjectW(attributes: *mut std::ffi::c_void, name: *const u16) -> *mut std::ffi::c_void;
    fn AssignProcessToJobObject(job: *mut std::ffi::c_void, process: *mut std::ffi::c_void) -> i32;
    fn TerminateJobObject(job: *mut std::ffi::c_void, exit_code: u32) -> i32;
    fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
}

impl Group {
    fn new() -> Self {
        #[cfg(windows)]
        // SAFETY: no attributes, no name: a new job object of this process's.
        let job = unsafe { CreateJobObjectW(std::ptr::null_mut(), std::ptr::null()) } as usize;
        Self {
            state: Mutex::new(GroupState {
                stopped: false,
                #[cfg(windows)]
                job,
                #[cfg(not(windows))]
                running: None,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, GroupState> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Starts `command` in the group, unless it was stopped (`None`). Held
    /// locked, so a stop can't come between the start and joining the group.
    fn spawn(&self, command: &mut Command) -> std::io::Result<Option<std::process::Child>> {
        #[cfg_attr(windows, allow(unused_mut))]
        let mut state = self.lock();
        if state.stopped {
            return Ok(None);
        }
        let child = command.spawn()?;
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            if state.job != 0 {
                // SAFETY: the job's handle, and the child's, both open.
                unsafe { AssignProcessToJobObject(state.job as *mut _, child.as_raw_handle()) };
            }
        }
        #[cfg(not(windows))]
        {
            state.running = Some(child.id());
        }
        Ok(Some(child))
    }

    fn ended(&self, _child: &std::process::Child) {
        #[cfg(not(windows))]
        {
            self.lock().running = None;
        }
    }

    fn stopped(&self) -> bool {
        self.lock().stopped
    }

    fn stop(&self) {
        let mut state = self.lock();
        state.stopped = true;
        #[cfg(windows)]
        if state.job != 0 {
            // SAFETY: the job's handle, open until the group is dropped.
            unsafe { TerminateJobObject(state.job as *mut _, 1) };
        }
        #[cfg(not(windows))]
        if let Some(pid) = state.running {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            let job = self.lock().job;
            if job != 0 {
                // SAFETY: closed once; the programs in it go on (they were
                // stopped already if the build was cancelled).
                unsafe { CloseHandle(job as *mut _) };
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// A fake build tool: Windows' own command prompt running `script`.
    fn step(name: &str, script: &str) -> BuildStep {
        let cmd = PathBuf::from(std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into()));
        BuildStep { name: name.into(), program: cmd, args: vec!["/d".into(), "/c".into(), script.into()] }
    }

    fn lines(said: &[BuildEvent]) -> Vec<&str> {
        said.iter().filter_map(|e| if let BuildEvent::Line(l) = e { Some(l.as_str()) } else { None }).collect()
    }

    fn end(said: &[BuildEvent]) -> Option<&BuildEnd> {
        said.iter().find_map(|e| if let BuildEvent::Finished(end) = e { Some(end) } else { None })
    }

    #[test]
    fn steps_run_in_order_and_say_each_line() {
        let mut job = BuildJob::start(vec![step("set up", "echo configured"), step("build", "echo one& echo two 1>&2")]);
        let said = job.wait(Duration::from_secs(30));
        assert!(job.is_finished());
        assert_eq!(said.first(), Some(&BuildEvent::Step("set up".into())));
        let mut said_lines = lines(&said);
        said_lines.sort();
        assert_eq!(said_lines, ["configured", "one", "two "], "the output and the errors, each line");
        assert_eq!(end(&said), Some(&BuildEnd::Succeeded));
        assert!(said.iter().position(|e| *e == BuildEvent::Step("build".into())) > said.iter().position(|e| *e == BuildEvent::Line("configured".into())));
    }

    #[test]
    fn a_failing_step_ends_it_with_why_and_the_next_doesnt_run() {
        let mut job = BuildJob::start(vec![step("build", "echo Door.cpp(7,5): error C2065: oops& exit 2"), step("never", "echo never")]);
        let said = job.wait(Duration::from_secs(30));
        assert_eq!(lines(&said), ["Door.cpp(7,5): error C2065: oops"]);
        assert_eq!(end(&said), Some(&BuildEnd::Failed("cmd couldn't build the game's C++ (exit code 2)".into())));
        assert!(!said.contains(&BuildEvent::Step("never".into())));
    }

    #[test]
    fn a_program_that_isnt_there_says_so() {
        let missing = BuildStep { name: "build".into(), program: PathBuf::from(r"C:\nowhere\cmake.exe"), args: vec![] };
        let said = BuildJob::start(vec![missing]).wait(Duration::from_secs(30));
        let Some(BuildEnd::Failed(why)) = end(&said) else { panic!("{said:?}") };
        assert!(why.starts_with(r"couldn't run CMake (C:\nowhere\cmake.exe)"), "{why}");
    }

    /// Cancelled while a program it started runs (`ping`, started by the
    /// command prompt, holding the output open): both stop at once.
    #[test]
    fn cancel_stops_the_programs_it_started() {
        let mut job = BuildJob::start(vec![step("build", "echo started& ping -n 60 127.0.0.1 >nul& echo not stopped"), step("next", "echo next")]);
        let mut first = Vec::new();
        let start = Instant::now();
        while !lines(&first).contains(&"started") {
            assert!(start.elapsed() < Duration::from_secs(10), "{first:?}");
            first.extend(job.wait(Duration::from_millis(100)));
        }
        let asked = Instant::now();
        job.cancel();
        let said = job.wait(Duration::from_secs(20));
        assert_eq!(end(&said), Some(&BuildEnd::Cancelled), "{said:?}");
        assert!(asked.elapsed() < Duration::from_secs(10), "stopped, not waited for: {:?}", asked.elapsed());
        assert!(!lines(&said).contains(&"not stopped") && !said.contains(&BuildEvent::Step("next".into())));
    }
}
