/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:20:56.669335
+ Revised: 	2026/12/15 13:30:40.011479
*/

//! A test barrier that breaks after a while instead of hanging, for the fan-out tests.

use std::{
    sync::{Condvar, Mutex, PoisonError},
    time::Duration,
};

/// How long a test waits for the others before it gives up.
pub const WAIT: Duration = Duration::from_secs(5);

/// Python's `threading.Barrier` with `wait(timeout=5)`: those who wait too long break it (and everyone waiting
/// at it), so a fan-out that runs the items one after another fails the test instead of hanging it.
pub struct Barrier {
    /// How many are waiting, which round it is, and whether it broke.
    state: Mutex<(usize, u64, bool)>,
    opened: Condvar,
    parties: usize,
}

impl Barrier {
    pub fn new(parties: usize) -> Self {
        Self {
            state: Mutex::new((0, 0, false)),
            opened: Condvar::new(),
            parties,
        }
    }

    /// Waits until `parties` are here (then the next round starts), or breaks it after [`WAIT`].
    pub fn wait(&self) -> Result<(), &'static str> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.2 {
            return Err("the barrier broke");
        }
        let round = state.1;
        state.0 += 1;
        if state.0 == self.parties {
            (state.0, state.1) = (0, round + 1);
            self.opened.notify_all();
            return Ok(());
        }
        let (mut state, _) = self
            .opened
            .wait_timeout_while(state, WAIT, |s| s.1 == round && !s.2)
            .unwrap_or_else(PoisonError::into_inner);
        if state.1 != round {
            return Ok(());
        }
        state.2 = true;
        self.opened.notify_all();
        Err("the barrier broke")
    }
}

#[test]
fn unit_the_test_barrier_breaks_instead_of_hanging() {
    let barrier = Barrier::new(2);
    assert_eq!(barrier.wait(), Err("the barrier broke"));
    // Broken: whoever waits next is let go at once with the same error.
    let started = std::time::Instant::now();
    assert_eq!(barrier.wait(), Err("the barrier broke"));
    assert!(started.elapsed() < WAIT);
}
