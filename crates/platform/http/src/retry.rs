/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:52.780635
+ Revised: 	2026/12/15 12:17:40.890550
*/

//! A second and third try for reads that failed for a moment (the Python app's `adapters/http_retry.py`), and
//! the stop that ends the waits between tries when the app shuts down.

use std::{
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::Duration,
};

/// How many times a read is sent at most.
pub const ATTEMPTS: u32 = 3;
/// The wait before the second try; doubled before each later one.
pub const BACKOFF: Duration = Duration::from_secs(1);
/// The longest wait between tries, whatever `Retry-After` asks.
pub const MAX_WAIT: Duration = Duration::from_secs(10);
/// The answers a read is tried again after.
pub const TRANSIENT_STATUSES: [u16; 4] = [429, 502, 503, 504];

/// Ends the waits between tries at shutdown: a thread waiting to try again wakes at once and gives up with the
/// last answer or error, and no read is tried again until [`Stopper::resume`]. Clones share one state.
#[derive(Clone, Debug, Default)]
pub struct Stopper(Arc<(Mutex<bool>, Condvar)>);

impl Stopper {
    /// Called on shutdown.
    pub fn stop(&self) {
        self.update(|stopped| *stopped = true);
    }

    /// Allows retries again (a client used after a stop, and tests).
    pub fn resume(&self) {
        self.update(|stopped| *stopped = false);
    }

    pub fn is_stopped(&self) -> bool {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits `pause`, or less when stopped meanwhile; whether the retries may go on.
    pub fn wait(&self, pause: Duration) -> bool {
        let (stopped, wake) = &*self.0;
        let stopped = stopped.lock().unwrap_or_else(PoisonError::into_inner);
        let (stopped, _) = wake
            .wait_timeout_while(stopped, pause, |stopped| !*stopped)
            .unwrap_or_else(PoisonError::into_inner);
        !*stopped
    }

    fn update(&self, change: impl FnOnce(&mut bool)) {
        let (stopped, wake) = &*self.0;
        change(&mut stopped.lock().unwrap_or_else(PoisonError::into_inner));
        wake.notify_all();
    }
}

/// The wait before try `attempt + 1`: the doubled backoff, or what a 429 asked, never over [`MAX_WAIT`].
pub(crate) fn pause_before(attempt: u32, asked: Option<Duration>) -> Duration {
    asked
        .unwrap_or(BACKOFF * 2_u32.pow(attempt - 1))
        .min(MAX_WAIT)
}

/// The seconds a `Retry-After` header asks to wait; `None` when absent or not a number of seconds (a date, a
/// word, a negative number, `nan`).
pub(crate) fn retry_after(value: Option<&str>) -> Option<Duration> {
    let seconds: f64 = value?.trim().parse().ok()?;
    (seconds >= 0.0).then(|| Duration::try_from_secs_f64(seconds).unwrap_or(MAX_WAIT))
}

/// Whether a request that failed with `error` may be tried again: the connection could not be made, or it
/// timed out. Any other fault (a dropped connection, an answer that can't be read) is final.
pub(crate) fn is_transient(error: &ureq::Error) -> bool {
    match error {
        ureq::Error::Timeout(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => true,
        ureq::Error::Io(error) => matches!(
            error.kind(),
            std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::TimedOut
        ),
        _ => false,
    }
}
