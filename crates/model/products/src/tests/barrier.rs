/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 14:48:23.216307
+ Revised: 	2026/12/15 15:19:47.518893
*/

//! A barrier whose wait gives up after five seconds (Python's `threading.Barrier(n).wait(timeout=5)`), so a test
//! of work meant to run side by side fails instead of hanging when it runs one after the other.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

pub(crate) struct Barrier {
    arrived: Mutex<usize>,
    all_in: Condvar,
    parties: usize,
}

impl Barrier {
    pub(crate) fn new(parties: usize) -> Self {
        Self {
            arrived: Mutex::new(0),
            all_in: Condvar::new(),
            parties,
        }
    }

    /// Waits until `parties` threads have come; panics after five seconds.
    pub(crate) fn wait(&self) {
        let mut arrived = self.arrived.lock().unwrap_or_else(PoisonError::into_inner);
        *arrived += 1;
        self.all_in.notify_all();
        let (arrived, timeout) = self
            .all_in
            .wait_timeout_while(arrived, Duration::from_secs(5), |count| {
                *count < self.parties
            })
            .unwrap_or_else(PoisonError::into_inner);
        drop(arrived);
        assert!(
            !timeout.timed_out(),
            "the barrier broke: one after the other"
        );
    }
}
