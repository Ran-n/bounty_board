/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.521151
+ Revised: 	2026/12/21 15:42:45.260716
*/

//! The daily check: [`LicenceChecks`] checks the licence online whenever a check is due, on a thread of its own
//! that never holds up the window, and tells each listener (on that thread) when the outcome's kind changes; a
//! renewed token isn't a change.

use crate::TARGET;
use crate::licence::Licence;
use crate::online::LicenceCheckFailed;
use crate::ports::LicenceStoreError;
use crate::status::{LicenceKind, LicenceStatus};
use bounty_board_core::{StopSignal, panics::panic_text};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::Duration,
};

/// Waits after failed checks, one after the other, the last one repeated.
pub const BACKOFF: [Duration; 4] = [
    Duration::from_secs(60),
    Duration::from_secs(5 * 60),
    Duration::from_secs(15 * 60),
    Duration::from_secs(3600),
];
/// The checker wakes at least this often, to save the time seen and to notice a check that came due.
pub const LONGEST_SLEEP: Duration = Duration::from_secs(10 * 60);
/// How long [`LicenceChecks::stop`] waits for a check under way (two requests, 15 s each at most).
pub const STOP_TIMEOUT: Duration = Duration::from_secs(20);
/// The checker thread's name.
pub const THREAD_NAME: &str = "bounty-board-licence";

/// What the checker needs of the licence ([`Licence`] is one).
pub trait CheckedLicence: Send + Sync {
    fn status(&self) -> LicenceStatus;

    fn time_until_due(&self) -> Duration;

    fn needs_check(&self) -> bool {
        self.time_until_due() == Duration::ZERO
    }

    fn check(&self) -> Result<LicenceStatus, LicenceCheckFailed>;

    fn save_time_seen(&self) -> Result<(), LicenceStoreError>;
}

impl CheckedLicence for Licence {
    fn status(&self) -> LicenceStatus {
        Licence::status(self)
    }

    fn time_until_due(&self) -> Duration {
        Licence::time_until_due(self)
    }

    fn check(&self) -> Result<LicenceStatus, LicenceCheckFailed> {
        Licence::check(self)
    }

    fn save_time_seen(&self) -> Result<(), LicenceStoreError> {
        Licence::save_time_seen(self)
    }
}

/// Told the new status when its kind changes.
pub type Listener = Arc<dyn Fn(&LicenceStatus) + Send + Sync>;
/// Sleeps for a while, or until the checks are stopped.
type Wait = Box<dyn Fn(Duration) + Send + Sync>;

/// Where a round left the checker.
#[derive(Default)]
struct Round {
    reported: Option<LicenceKind>,
    failures: usize,
    /// How long the last round asked to wait before trying a failed check again (zero after any other).
    retry_in: Duration,
}

/// The checker's state, shared with its thread.
struct Checker {
    licence: Arc<dyn CheckedLicence>,
    listeners: Mutex<Vec<Listener>>,
    stop: StopSignal,
    wait: Wait,
    round: Mutex<Round>,
}

/// The thread under way, and word from it when it ends.
struct Running {
    handle: thread::JoinHandle<()>,
    ended: mpsc::Receiver<()>,
}

/// Checks the licence online whenever a check is due, on a thread of its own.
pub struct LicenceChecks {
    checker: Arc<Checker>,
    running: Mutex<Option<Running>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LicenceChecks {
    pub fn new(licence: Arc<dyn CheckedLicence>) -> Self {
        let stop = StopSignal::new();
        let sleeper = stop.clone();
        Self::build(
            licence,
            stop,
            Box::new(move |wait| {
                sleeper.wait(wait);
            }),
        )
    }

    /// Checks that sleep through `wait` instead of the stop flag (tests: it gets how long to sleep, and may stop
    /// the checks through [`stop_signal`](Self::stop_signal)).
    pub fn with_wait(licence: Arc<dyn CheckedLicence>, stop: StopSignal, wait: Wait) -> Self {
        Self::build(licence, stop, wait)
    }

    fn build(licence: Arc<dyn CheckedLicence>, stop: StopSignal, wait: Wait) -> Self {
        let checker = Checker {
            licence,
            listeners: Mutex::new(Vec::new()),
            stop,
            wait,
            round: Mutex::new(Round::default()),
        };
        Self {
            checker: Arc::new(checker),
            running: Mutex::new(None),
        }
    }

    /// The licence these checks check.
    pub fn licence(&self) -> &Arc<dyn CheckedLicence> {
        &self.checker.licence
    }

    /// The flag that stops the checks.
    pub fn stop_signal(&self) -> StopSignal {
        self.checker.stop.clone()
    }

    pub fn subscribe(&self, listener: Listener) {
        locked(&self.checker.listeners).push(listener);
    }

    /// Starts the checker thread.
    pub fn start(&self) -> std::io::Result<()> {
        locked(&self.checker.round).reported = Some(self.checker.licence.status().kind);
        let checker = Arc::clone(&self.checker);
        let (ended, done) = mpsc::channel();
        let handle = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                checker.run();
                // nobody listening any more means nobody waits for the end: nothing to tell
                let _ = ended.send(());
            })
            .inspect_err(
                |error| tracing::error!(target: TARGET, "no licence check thread: {error}"),
            )?;
        *locked(&self.running) = Some(Running {
            handle,
            ended: done,
        });
        tracing::info!(target: TARGET, "licence checks started");
        Ok(())
    }

    /// Wakes the checker and waits for it, at most `timeout`; a check under way finishes first.
    pub fn stop(&self, timeout: Duration) {
        self.checker.stop.set();
        if let Some(running) = locked(&self.running).take() {
            // the thread's end drops the sender too, a panic included
            if running.ended.recv_timeout(timeout) != Err(mpsc::RecvTimeoutError::Timeout) {
                join(running.handle);
            } else {
                tracing::error!(
                    target: TARGET,
                    "the licence check thread did not stop within {:.0}s",
                    timeout.as_secs_f64()
                );
            }
        }
        tracing::info!(target: TARGET, "licence checks stopped");
    }

    /// One round: checks when due, reports a change, saves the time seen; how long to wait before the next.
    pub fn run_once(&self) -> Duration {
        self.checker.run_once()
    }

    /// The checker's loop, run on the calling thread until the checks are stopped.
    #[cfg(test)]
    pub(crate) fn run(&self) {
        self.checker.run();
    }

    /// Sets the kind last reported, as `start` does.
    #[cfg(test)]
    pub(crate) fn set_reported(&self, kind: LicenceKind) {
        locked(&self.checker.round).reported = Some(kind);
    }

    /// Takes on a thread as if `start` had started it (a thread that won't stop).
    #[cfg(test)]
    pub(crate) fn adopt(&self, handle: thread::JoinHandle<()>, ended: mpsc::Receiver<()>) {
        *locked(&self.running) = Some(Running { handle, ended });
    }

    /// Whether the thread ended within `timeout`.
    #[cfg(test)]
    pub(crate) fn ended_within(&self, timeout: Duration) -> bool {
        locked(&self.running)
            .as_ref()
            .is_some_and(|running| running.ended.recv_timeout(timeout).is_ok())
    }
}

fn join(handle: thread::JoinHandle<()>) {
    if let Err(panic) = handle.join() {
        tracing::error!(target: TARGET, "the licence check thread panicked: {}", panic_text(panic.as_ref()));
    }
}

impl Checker {
    fn run(&self) {
        while !self.stop.is_set() {
            let wait = self.run_once();
            (self.wait)(wait.min(LONGEST_SLEEP));
            let retry_in = locked(&self.round).retry_in;
            self.sit_out(retry_in.saturating_sub(LONGEST_SLEEP));
        }
        self.save_time_seen();
    }

    /// The rest of a failed check's wait: waking early would ask the server again before the backoff, or the
    /// time it asked for, is over. The time seen is still saved at each wake.
    fn sit_out(&self, mut left: Duration) {
        while !left.is_zero() && !self.stop.is_set() {
            self.save_time_seen();
            (self.wait)(left.min(LONGEST_SLEEP));
            left = left.saturating_sub(LONGEST_SLEEP);
        }
    }

    fn run_once(&self) -> Duration {
        locked(&self.round).retry_in = Duration::ZERO;
        let wait = match catch_unwind(AssertUnwindSafe(|| self.check_if_due())) {
            Ok(wait) => wait,
            Err(panic) => {
                // a bug must not end the checks: logged, tried again after the longest backoff
                tracing::error!(target: TARGET, "licence check failed unexpectedly: {}", panic_text(panic.as_ref()));
                let wait = BACKOFF[BACKOFF.len() - 1];
                locked(&self.round).retry_in = wait;
                wait
            }
        };
        self.save_time_seen();
        wait
    }

    fn check_if_due(&self) -> Duration {
        let licence = &self.licence;
        if !licence.needs_check() {
            return licence.time_until_due();
        }
        let outcome = match licence.check() {
            Ok(outcome) => outcome,
            Err(failed) => return self.back_off(&failed),
        };
        locked(&self.round).failures = 0;
        self.report(&outcome);
        let due = licence.time_until_due();
        if due.is_zero() { BACKOFF[0] } else { due }
    }

    /// The wait after a failed check: the next backoff, or longer when the server asked for longer.
    fn back_off(&self, failed: &LicenceCheckFailed) -> Duration {
        let mut round = locked(&self.round);
        let wait = BACKOFF[round.failures.min(BACKOFF.len() - 1)];
        round.failures += 1;
        tracing::warn!(target: TARGET, "licence check failed, trying again in {wait:?}: {failed}");
        round.retry_in = wait.max(failed.retry_after.unwrap_or(Duration::ZERO));
        round.retry_in
    }

    fn report(&self, outcome: &LicenceStatus) {
        {
            let mut round = locked(&self.round);
            if round.reported == Some(outcome.kind) {
                return;
            }
            round.reported = Some(outcome.kind);
        }
        tracing::info!(target: TARGET, "licence is now {}", outcome.kind);
        let listeners = locked(&self.listeners).clone();
        for listener in &listeners {
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| listener(outcome))) {
                tracing::error!(target: TARGET, "a licence listener failed; checks go on: {}", panic_text(panic.as_ref()));
            }
        }
    }

    fn save_time_seen(&self) {
        if let Err(error) = self.licence.save_time_seen() {
            tracing::error!(target: TARGET, "couldn't save the time seen: {error}");
        }
    }
}
