/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:05.345662
+ Revised: 	2026/12/20 01:11:24.159999
*/

//! The background writer of the settings file. A change is applied in memory at once (so the window reads it
//! straight away) and written by one thread, [`WRITER_THREAD`]: a burst of changes becomes one write of the
//! newest state, and the file is never written on the thread that changed the setting (the window's).

use crate::preferences::Settings;
use bounty_board_core::panics::panic_text;
use bounty_board_core::python::repr::float_json;
use std::{
    backtrace::Backtrace,
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

pub(crate) const TARGET: &str = "bounty_board::settings";
/// The writer thread's name.
pub const WRITER_THREAD: &str = "bounty-board-settings-writer";
/// How long the writer may take to write what is pending at shutdown: a write takes milliseconds, a locked file
/// is retried for about half a second, so this only bounds a disk that has stopped answering.
pub const CLOSE_TIMEOUT: Duration = Duration::from_secs(10);

/// Why the settings could not be written.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The file system refused (locked, read-only, the disk full…).
    #[error("{0}")]
    File(#[from] io::Error),
    /// Anything else: a bug.
    #[error("{0}")]
    Unexpected(String),
}

/// Writes the settings somewhere.
pub type WriteSettings = Box<dyn Fn(&Settings) -> Result<(), SaveError> + Send + Sync>;
/// Told of a failed write, on the writer's thread.
pub type OnFailed = Box<dyn Fn(&SaveError) + Send + Sync>;

/// Where the writer thread is.
#[derive(Default, PartialEq, Eq)]
enum Thread {
    #[default]
    NotStarted,
    Running,
    Finished,
}

#[derive(Default)]
struct State {
    pending: Option<Arc<Settings>>,
    /// A write is under way: flushing waits for it as well as for what is pending.
    busy: bool,
    closed: bool,
    thread: Thread,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    write: WriteSettings,
    on_failed: OnFailed,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes `settings`, logging and reporting a failure, a bug (a panic) in the write included; the thread lives
    /// on.
    fn store(&self, settings: &Settings) {
        let written =
            catch_unwind(AssertUnwindSafe(|| (self.write)(settings))).unwrap_or_else(|panic| {
                Err(SaveError::Unexpected(panic_text(panic.as_ref()).to_owned()))
            });
        let Err(error) = written else {
            tracing::info!(target: TARGET, "settings saved");
            return;
        };
        match &error {
            SaveError::File(cause) => {
                tracing::error!(target: TARGET, "could not save the settings: {cause}");
            }
            SaveError::Unexpected(bug) => {
                let backtrace = Backtrace::force_capture();
                tracing::error!(target: TARGET, ?backtrace, "saving the settings failed: {bug:?}");
            }
        }
        if let Err(panic) = catch_unwind(AssertUnwindSafe(|| (self.on_failed)(&error))) {
            let (what, backtrace) = (panic_text(panic.as_ref()), Backtrace::force_capture());
            tracing::error!(target: TARGET, ?backtrace, "telling of a failed save failed: {what}");
        }
    }

    /// Closed, with no thread left: what was pending, to write some other way.
    fn close_now(&self) -> Option<Arc<Settings>> {
        let mut state = self.state();
        (state.closed, state.thread) = (true, Thread::Finished);
        state.pending.take()
    }

    fn run(&self) {
        let _finished = Finished(self);
        loop {
            let settings = {
                let mut state = self.state();
                while state.pending.is_none() && !state.closed {
                    state = self
                        .changed
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                let Some(settings) = state.pending.take() else {
                    break; // closed, and nothing is left to write
                };
                state.busy = true;
                settings
            };
            let _written = Written(self);
            self.store(&settings);
        }
    }
}

/// Ends a write: not busy any more, whatever happened in it.
struct Written<'a>(&'a Shared);

impl Drop for Written<'_> {
    fn drop(&mut self) {
        self.0.state().busy = false;
        self.0.changed.notify_all();
    }
}

/// Ends the writer thread, however it ends: closed (later changes are written by whoever makes them) and finished.
struct Finished<'a>(&'a Shared);

impl Drop for Finished<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        (state.closed, state.busy, state.thread) = (true, false, Thread::Finished);
        drop(state);
        self.0.changed.notify_all();
    }
}

/// Starts a thread (a seam: the tests make it refuse, as Windows may when out of resources).
pub(crate) type Spawn = fn(thread::Builder, Box<dyn FnOnce() + Send>) -> io::Result<()>;

fn spawn_thread(builder: thread::Builder, run: Box<dyn FnOnce() + Send>) -> io::Result<()> {
    builder.spawn(run).map(drop)
}

/// Writes settings on one thread, in the order they were made. A change made while an earlier one waits replaces
/// it: a burst of changes is one write of the newest state. A failed write is logged and handed to `on_failed` on
/// the writer's thread; the next change is written as usual.
pub struct SettingsWriter {
    shared: Arc<Shared>,
    spawn: Spawn,
}

impl SettingsWriter {
    pub fn new(write: WriteSettings, on_failed: OnFailed) -> Self {
        Self::spawned_by(write, on_failed, spawn_thread)
    }

    pub(crate) fn spawned_by(write: WriteSettings, on_failed: OnFailed, spawn: Spawn) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
            write,
            on_failed,
        });
        Self { shared, spawn }
    }

    /// Queues `settings` for writing; after [`close`](Self::close) it is written here, since nothing else will.
    pub fn submit(&self, settings: Arc<Settings>) {
        let mut state = self.shared.state();
        if state.closed {
            drop(state);
            tracing::warn!(target: TARGET, "settings changed after the writer closed: writing them on this thread");
            self.shared.store(&settings);
            return;
        }
        state.pending = Some(settings);
        let first = state.thread == Thread::NotStarted;
        if first {
            state.thread = Thread::Running;
        }
        drop(state);
        self.shared.changed.notify_all();
        if first {
            self.start();
        }
    }

    fn start(&self) {
        let (shared, dispatch) = (
            Arc::clone(&self.shared),
            tracing::dispatcher::get_default(Clone::clone),
        );
        let builder = thread::Builder::new().name(WRITER_THREAD.to_owned());
        let run = move || tracing::dispatcher::with_default(&dispatch, || shared.run());
        let spawned = (self.spawn)(builder, Box::new(run));
        if let Err(error) = spawned {
            // No thread: each change is written by whoever makes it, as after a close (this one at once).
            tracing::error!(target: TARGET, "no settings writer thread ({error}): writing on the caller's");
            if let Some(settings) = self.shared.close_now() {
                self.shared.store(&settings);
            }
        }
    }

    /// Waits until nothing is pending or being written; whether that happened within `timeout`.
    pub fn flush(&self, timeout: Duration) -> bool {
        let state = self.shared.state();
        let (state, _) = self
            .shared
            .changed
            .wait_timeout_while(state, timeout, |s| s.pending.is_some() || s.busy)
            .unwrap_or_else(PoisonError::into_inner);
        state.pending.is_none() && !state.busy
    }

    /// Writes what is pending, then stops the thread; a thread that hangs is logged, not waited for forever.
    pub fn close(&self, timeout: Duration) {
        let mut state = self.shared.state();
        state.closed = true;
        self.shared.changed.notify_all();
        if state.thread == Thread::NotStarted {
            return;
        }
        let (state, _) = self
            .shared
            .changed
            .wait_timeout_while(state, timeout, |s| s.thread != Thread::Finished)
            .unwrap_or_else(PoisonError::into_inner);
        if state.thread != Thread::Finished {
            tracing::error!(
                target: TARGET,
                "the settings writer did not finish within {} s: the last change may be lost",
                float_json(timeout.as_secs_f64())
            );
        }
    }
}
