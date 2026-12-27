/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/27 11:32:43.504201
+ Revised: 	2026/12/27 12:27:42.888140
*/

//! The automatic check for new versions: [`UpdateWatch`] makes one [`FIRST_CHECK_DELAY`] after it starts and then
//! whenever [`UpdateChecker::due`] says so, on a thread of its own. The site check, which can take minutes, holds it up
//! no more, so a new version is told seconds after the app opens.

use crate::checker::UpdateChecker;
use bounty_board_core::{StopSignal, panics::panic_text};
use jiff::Timestamp;
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

const TARGET: &str = "bounty_board::update";
/// The check at the start waits this long, so the window is drawn before it.
pub const FIRST_CHECK_DELAY: Duration = Duration::from_secs(2);
/// The watch's thread.
pub const THREAD_NAME: &str = "bounty-board-update";

/// Told, on the watch's thread, that a check ended.
type Listener = Arc<dyn Fn() + Send + Sync>;

/// Makes the automatic checks until it is stopped.
pub struct UpdateWatch {
    checker: Arc<UpdateChecker>,
    /// How often it looks whether a check is due: by the clock, so a PC that slept checks as soon as it is back.
    tick: Duration,
    stop: StopSignal,
    listeners: Mutex<Vec<Listener>>,
    /// When the last check the listeners were told of ended, whoever made it.
    told_of: Mutex<Option<Timestamp>>,
}

impl UpdateWatch {
    pub fn new(checker: Arc<UpdateChecker>, tick: Duration) -> Self {
        Self {
            checker,
            tick,
            stop: StopSignal::new(),
            listeners: Mutex::default(),
            told_of: Mutex::default(),
        }
    }

    /// `listener` whenever a check ended, whatever it found: one of the watch's, or, at its next look, one made
    /// elsewhere.
    pub fn subscribe(&self, listener: impl Fn() + Send + Sync + 'static) {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::new(listener));
    }

    /// Starts the thread, which logs to the subscriber of the one that starts it.
    pub fn start(self: &Arc<Self>) -> io::Result<()> {
        let watch = Arc::clone(self);
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || tracing::dispatcher::with_default(&dispatch, || watch.run()))?;
        Ok(())
    }

    /// No further check. One under way only reads, so it is left to end by itself: a quit never waits for a forge.
    pub fn stop(&self) {
        self.stop.set();
    }

    /// The thread's work, on the calling thread.
    #[cfg(test)]
    pub(crate) fn run_to_the_end(&self) {
        self.run();
    }

    fn run(&self) {
        let mut wait = FIRST_CHECK_DELAY;
        while !self.stop.wait(wait) {
            self.look();
            wait = self.tick;
        }
    }

    /// Checks when one is due, and tells the listeners of a check they don't know of. A bug in either is logged, and the watch goes on.
    pub(crate) fn look(&self) {
        let looked = catch_unwind(AssertUnwindSafe(|| {
            self.checker.check_if_due();
            if self.is_news() && !self.stop.is_set() {
                self.tell();
            }
        }));
        if let Err(panic) = looked {
            let said = panic_text(panic.as_ref());
            tracing::error!(target: TARGET, "the check for a new version failed unexpectedly: {said}");
        }
    }

    /// Whether a check ended since the listeners were last told.
    fn is_news(&self) -> bool {
        let ended = self.checker.status().checked_at;
        let mut told_of = self.told_of.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *told_of, ended) != ended
    }

    fn tell(&self) {
        let listeners = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for listener in listeners {
            listener();
        }
    }
}
