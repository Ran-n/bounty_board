/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:18.059787
+ Revised: 	2026/12/15 20:24:18.059787
*/

//! A barrier that gives up after a while (Python's `threading.Barrier(n).wait(timeout=5)`): work done one after
//! another, instead of side by side, never meets and fails instead of hanging the test.

use crate::notify::NotifyError;
use crate::testing::Hook;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

pub(super) struct Meeting {
    parties: usize,
    arrived: Mutex<usize>,
    all_here: Condvar,
}

impl Meeting {
    pub(super) fn new(parties: usize) -> Arc<Self> {
        Arc::new(Self {
            parties,
            arrived: Mutex::new(0),
            all_here: Condvar::new(),
        })
    }

    /// Waits until every party is here; `false` when they weren't within five seconds.
    pub(super) fn wait(&self) -> bool {
        let mut arrived = self.arrived.lock().unwrap_or_else(PoisonError::into_inner);
        *arrived += 1;
        self.all_here.notify_all();
        let (arrived, waited) = self
            .all_here
            .wait_timeout_while(arrived, Duration::from_secs(5), |n| *n < self.parties)
            .unwrap_or_else(PoisonError::into_inner);
        drop(arrived);
        !waited.timed_out()
    }

    /// A notifier hook that waits here before each message, failing the message when the others never came.
    pub(super) fn hook(self: &Arc<Self>) -> Hook {
        let meeting = Arc::clone(self);
        Arc::new(move |_, _| {
            if meeting.wait() {
                Ok(())
            } else {
                Err(NotifyError(
                    "the others never came: sent one after another".to_owned(),
                ))
            }
        })
    }
}
