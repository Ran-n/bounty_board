/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 10:23:02.728073
+ Revised: 	2026/12/24 19:21:24.834941
*/

//! A start of the program, in the Python app's order (`__main__.py`): a web window's process does only that; the app opens its log, installs the crash hooks and writes its header, waits for the copy an update
//! replaced, takes the one-copy lock (or hands over to the copy that has it), holds the installer's mark, builds the
//! use cases, tells the PC what it must once, wires every quit path to the shutdown steps and opens the window.
//!
//! The shutdown steps run in the Python app's order (docs/architecture.md): the tray, what works behind the window
//! ([`crate::composition::hold`]), the instance lock, then the installer's mark. Each step of a start is a method of
//! [`World`], so the order is tested on a recording one; [`Real`] is the app's.

mod app_id;
mod handed;
mod logon;
mod real;

#[cfg(test)]
mod tests;

pub use app_id::{APP_ID_KEY, register_app_id};
pub use handed::Handed;
pub use logon::carry_over_logon;
pub use real::{Real, pc};

use crate::{failure::Failure, options::Entry, shutdown::Shutdown};
use bounty_board_core::panics;
use bounty_board_ui_workspace::Tray;
use std::{
    ffi::OsString,
    panic::AssertUnwindSafe,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

/// How long a quit path that arrives second waits for the steps the first one runs.
pub const SHUTDOWN_WAIT: Duration = Duration::from_secs(4);
const TARGET: &str = "bounty_board::startup";
const EXIT: &str = "bounty_board::exit";

/// What a start of the program is made of, in the order [`program`] asks for it.
pub trait World {
    /// The data folder and the log in it; `Err` says why there is neither, and what to tell the person.
    fn open_log(&mut self) -> Result<(), Failure>;
    /// Log every panic from here on ([`crate::crash_hooks`]).
    fn install_crash_hooks(&mut self);
    /// The run's header, written before the lock is asked for: a second launch is in the log too.
    fn write_header(&mut self);
    /// Run a web window's process (`sign-in`, `read-page`) to its end: its exit code.
    fn web_window(&mut self, mode: &'static str) -> i32;
    /// Replace the program as an administrator (`--replace-installed`), given what follows the flag: its exit code.
    fn replace(&mut self, arguments: &[OsString]) -> u8;
    /// Wait for the setup of a copy for all users and open the app (`--reopen-after-setup`), given what follows the
    /// flag: its exit code.
    fn reopen(&mut self, arguments: &[OsString]) -> u8;
    /// Wait for the copy an update replaced (`BOUNTY_BOARD_WAIT_PID`) to quit: it holds the lock until then.
    fn wait_for_old(&mut self, pid: u32);
    /// Take the one-copy lock; `false` when another copy holds it.
    fn take_lock(&mut self) -> Result<bool, Failure>;
    /// Ask the copy that holds the lock to show its window.
    fn show_existing(&mut self);
    /// Hold the installer's running mark.
    fn hold_mark(&mut self);
    /// Hear quits from the console, and second launches, on `wires`.
    fn listen(&mut self, wires: &Wires);
    /// Put the use cases together on their adapters.
    fn build(&mut self) -> Result<(), Failure>;
    /// Tell the PC what this start must once: the 0.x logon entry carried over, the app's AppUserModelID.
    fn settle(&mut self);
    /// Show the tray icon and add every shutdown step, in the Python app's order.
    fn hold(&mut self, wires: &Wires) -> Tray;
    /// Start what works behind the window.
    fn start(&mut self) -> Result<(), Failure>;
    /// Open the window and run until it quits.
    fn window(&mut self, wires: Wires, tray: Tray) -> Result<(), Failure>;
    /// Let the lock and the mark go: the start ended before [`World::hold`] gave them to the shutdown.
    fn release(&mut self);
    /// Say why the run ended: in the log, and to the person when it ended before the window.
    fn tell(&mut self, failure: &Failure);
}

/// The channels and the shutdown every quit path goes through.
pub struct Wires {
    pub shutdown: Arc<Shutdown>,
    pub quit_sender: async_channel::Sender<&'static str>,
    pub quit_requests: async_channel::Receiver<&'static str>,
    pub show_sender: async_channel::Sender<()>,
    pub show_requests: async_channel::Receiver<()>,
}

impl Wires {
    pub fn new() -> Self {
        let (quit_sender, quit_requests) = async_channel::unbounded();
        let (show_sender, show_requests) = async_channel::unbounded();
        Self {
            shutdown: Arc::new(Shutdown::new()),
            quit_sender,
            quit_requests,
            show_sender,
            show_requests,
        }
    }
}

impl Default for Wires {
    fn default() -> Self {
        Self::new()
    }
}

/// Run what `entry` asks for in `world`: the program's exit code. Only the app says it exited: a web window's process
/// logs to its own window's log, where such a line would read as the app quitting.
pub fn program(entry: Result<Entry, &'static str>, handed: &Handed, world: &mut dyn World) -> u8 {
    if let Ok(Entry::WebWindow(mode)) = entry {
        return exit_code(world.web_window(mode));
    }
    // Before any window, log file or lock: it may run as another account.
    if let Ok(Entry::Replace(arguments)) = &entry {
        return world.replace(arguments);
    }
    // Nor for this one: the app it opens takes them.
    if let Ok(Entry::Reopen(arguments)) = &entry {
        return world.reopen(arguments);
    }
    let code = the_app(entry, handed, world);
    let uptime_s = handed.started.elapsed().as_secs();
    tracing::info!(target: EXIT, code, uptime_s, "Bounty Board exited");
    code
}

/// The app's run, its log first: its exit code.
fn the_app(entry: Result<Entry, &'static str>, handed: &Handed, world: &mut dyn World) -> u8 {
    if let Err(failure) = world.open_log() {
        world.tell(&failure);
        return 1;
    }
    world.install_crash_hooks();
    world.write_header();
    let outcome = entry
        .map_err(Failure::start)
        .and_then(|_| app(handed, world));
    match outcome {
        Ok(()) => 0,
        Err(failure) => {
            world.tell(&failure);
            1
        }
    }
}

fn exit_code(code: i32) -> u8 {
    u8::try_from(code).unwrap_or(1)
}

/// The app, once its log is open: `Err` says why it couldn't run.
pub fn app(handed: &Handed, world: &mut dyn World) -> Result<(), Failure> {
    if let Some(pid) = handed.wait_pid {
        world.wait_for_old(pid);
    }
    if !world.take_lock()? {
        world.show_existing();
        return Ok(());
    }
    world.hold_mark();
    let wires = Wires::new();
    let _steps_on_any_exit = RunOnDrop::new(wires.shutdown.clone(), handed.started);
    // A bug before the window opens is said in the box too (Python's `except` while `app is None`): the app would
    // seem to do nothing. Then the panic goes on, and the shutdown steps run for "a fatal error".
    let ready = std::panic::catch_unwind(AssertUnwindSafe(|| until_window(world, &wires)));
    match ready {
        Ok(Ok(Some(tray))) => world.window(wires, tray),
        Ok(Ok(None)) => Ok(()),
        Ok(Err(failure)) => Err(failure),
        Err(panic) => {
            world.release();
            let said = panics::panic_text(&*panic);
            world.tell(&Failure::start(format!(
                "Bounty Board couldn't start: {said}"
            )));
            std::panic::resume_unwind(panic)
        }
    }
}

/// Every step of a start before the window: the tray it gets, or `None` when a quit came first.
fn until_window(world: &mut dyn World, wires: &Wires) -> Result<Option<Tray>, Failure> {
    world.listen(wires);
    if let Err(failure) = world.build() {
        world.release();
        return Err(failure);
    }
    if let Ok(reason) = wires.quit_requests.try_recv() {
        tracing::info!(target: EXIT, "{reason} before the window opened: quitting");
        world.release();
        return Ok(None);
    }
    world.settle();
    let tray = world.hold(wires);
    world.start()?;
    tracing::info!(target: TARGET, "Bounty Board started");
    Ok(Some(tray))
}

/// What a start holds until the app quits, each with the shutdown step that lets it go.
pub trait Holding {
    /// Show the tray icon; its step stops it.
    fn tray(&mut self, wires: &Wires) -> Tray;
    /// What works behind the window ([`crate::composition::hold`]).
    fn services(&mut self, shutdown: &Shutdown);
    fn instance_lock(&mut self, shutdown: &Shutdown);
    fn running_mark(&mut self, shutdown: &Shutdown);
}

/// Hold it all, the shutdown steps in the Python app's order: the tray, what works behind the window, the instance
/// lock, then the installer's mark.
pub fn hold_in_order(holding: &mut dyn Holding, wires: &Wires) -> Tray {
    let tray = holding.tray(wires);
    holding.services(&wires.shutdown);
    holding.instance_lock(&wires.shutdown);
    holding.running_mark(&wires.shutdown);
    tray
}

/// What the person is told of a start that failed for a reason only the log in `logs` gives.
pub fn start_failed(logs: &Path) -> String {
    bounty_board_i18n::t_with("startup.failed", &[("log", &logs.display())])
}

/// `38 s` under a minute, `14 min` under an hour, else `2 h 14 min`.
pub fn uptime(elapsed: Duration) -> String {
    let whole = elapsed.as_secs();
    if whole < 60 {
        return format!("{whole} s");
    }
    let (hours, minutes) = (whole / 3600, whole / 60 % 60);
    if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min")
    }
}

/// Runs the shutdown steps when the run ends any way at all, a panic included (after a quit they already ran), then
/// says how long the app ran.
struct RunOnDrop {
    shutdown: Arc<Shutdown>,
    since: Instant,
}

impl RunOnDrop {
    fn new(shutdown: Arc<Shutdown>, since: Instant) -> Self {
        Self { shutdown, since }
    }
}

impl Drop for RunOnDrop {
    fn drop(&mut self) {
        let reason = if std::thread::panicking() {
            "a fatal error"
        } else {
            "the window has quit"
        };
        self.shutdown.run(reason, SHUTDOWN_WAIT);
        let ran = uptime(self.since.elapsed());
        tracing::info!(target: EXIT, "Bounty Board stopped after {ran}");
    }
}
