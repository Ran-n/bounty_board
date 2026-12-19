/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.188491
+ Revised: 	2026/12/16 03:56:12.510005
*/

//! The automatic entries' own thread: a pass whenever one is due, at least every [`MAX_SLEEP`](super::MAX_SLEEP),
//! and the rules applied when they are due; started and stopped with the app.

use super::{AutoEntries, THREAD};
use crate::TARGET;
use crate::auto_entries::shifted;
use crate::ports::{Arming, EntryRules};
use crate::store_entries::locked;
use bounty_board_core::panics::panic_text;
use bounty_board_core::store::UnitOfWorkFactory;
use bounty_board_players::Players;
use bounty_board_stores::StoreEvents;
use jiff::SignedDuration;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

impl<F> AutoEntries<F>
where
    F: UnitOfWorkFactory + Clone + Send + Sync + 'static,
    F::Work: Players + StoreEvents + Arming + EntryRules,
{
    /// Starts the timer's thread.
    pub fn start(self: &Arc<Self>) -> std::io::Result<()> {
        self.stop.clear();
        let this = Arc::clone(self);
        let (done, ended) = mpsc::channel();
        // the thread logs where the thread that started it logs
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let handle = std::thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || {
                tracing::dispatcher::with_default(&dispatch, || this.run());
                // the receiver may be gone already (stopped by a drop): nothing waits to hear it then
                let _heard = done.send(());
            })?;
        *locked(&self.thread) = Some((handle, ended));
        tracing::info!(target: TARGET, "auto entries started");
        Ok(())
    }

    /// Stops the timer and waits for it, at most `timeout`; an entry call in flight ends with the HTTP client's own
    /// timeout.
    pub fn stop(&self, timeout: Duration) {
        self.stop.set();
        self.wake.set();
        let Some((handle, ended)) = locked(&self.thread).take() else {
            tracing::info!(target: TARGET, "auto entries stopped");
            return;
        };
        // a thread that panicked never says it ended: its channel just closes
        if ended.recv_timeout(timeout) == Err(mpsc::RecvTimeoutError::Timeout) {
            tracing::error!(target: TARGET, "thread {THREAD} did not stop within {:.0}s", timeout.as_secs_f64());
            return;
        }
        if handle.join().is_err() {
            tracing::error!(target: TARGET, "thread {THREAD} ended with a panic");
        }
        tracing::info!(target: TARGET, "auto entries stopped");
    }

    fn run(&self) {
        while !self.stop.is_set() {
            self.wake.clear();
            self.apply_rules();
            let fallback = shifted(self.clock.now(), self.max_sleep);
            // the next pass tries again: a bug in one pass must not end the timer
            let next_at = match catch_unwind(AssertUnwindSafe(|| self.tick())) {
                Ok(Ok(next_at)) => next_at,
                Ok(Err(error)) => {
                    tracing::error!(target: TARGET, "an automatic entry pass failed: {error}");
                    fallback
                }
                Err(panic) => {
                    tracing::error!(target: TARGET, "an automatic entry pass failed: {}", panic_text(&*panic));
                    fallback
                }
            };
            let wait = next_at
                .duration_since(self.clock.now())
                .clamp(SignedDuration::ZERO, self.max_sleep);
            self.wake.wait(wait.unsigned_abs());
        }
    }
}
