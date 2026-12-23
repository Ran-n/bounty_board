/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.733328
+ Revised: 	2026/12/19 22:51:07.733328
*/

//! A named thread the scheduler starts, that can be waited for with a time limit (std's `join` has none), and that
//! logs to the subscriber of the thread that started it.

use bounty_board_core::stop::StopSignal;
use std::io;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Sets the signal when dropped: at the thread's end, a panic included.
struct SetOnDrop(StopSignal);

impl Drop for SetOnDrop {
    fn drop(&mut self) {
        self.0.set();
    }
}

/// A running (or finished) thread.
#[derive(Debug)]
pub struct Worker {
    name: String,
    done: StopSignal,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    /// Starts `work` on a thread named `name`.
    pub fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> io::Result<Self> {
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let done = StopSignal::new();
        let finished = SetOnDrop(done.clone());
        let handle = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let _finished = finished;
                tracing::dispatcher::with_default(&dispatch, work);
            })?;
        Ok(Self {
            name: name.to_owned(),
            done,
            handle: Some(handle),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// A signal set once the thread has finished.
    pub fn finished(&self) -> StopSignal {
        self.done.clone()
    }

    /// Reaps the thread once it has finished; a panic it ended with is logged.
    pub fn reap(&mut self) {
        if self.done.is_set()
            && let Some(handle) = self.handle.take()
            && let Err(panic) = handle.join()
        {
            let said = bounty_board_core::panics::panic_text(panic.as_ref());
            tracing::error!(target: super::TARGET, "thread {} ended with a panic: {said}", self.name);
        }
    }
}

/// Waits up to `timeout` for `finished`; whether the thread is (now) done.
pub fn wait_for(finished: &StopSignal, timeout: Duration) -> bool {
    finished.wait(timeout) || finished.is_set()
}
