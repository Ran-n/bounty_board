/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:04:06.050387
+ Revised: 	2026/12/15 13:51:29.685554
*/

//! Who is told of a change, or of a failed write: called outside every lock (a listener may read or change the
//! settings itself), each in turn, one failing (a panic) logged without starving the rest. The log names the
//! panic's words and where it was caught (a backtrace); the panic's own place and trace are logged by the app's
//! panic hook, as Python's `logger.exception` logged the traceback.

use crate::writer::TARGET;
use bounty_board_core::panics::panic_text;
use std::{
    backtrace::Backtrace,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, PoisonError},
};

/// One listener, shared so the list can be copied out of its lock.
type Shared<A> = Arc<dyn Fn(&A) + Send + Sync>;

/// The listeners of one kind of news.
pub(crate) struct Audience<A: ?Sized> {
    listeners: Mutex<Vec<Shared<A>>>,
    /// Names them in the log ("a settings listener").
    name: &'static str,
}

impl<A: ?Sized> Audience<A> {
    pub fn new(name: &'static str) -> Self {
        Self {
            listeners: Mutex::default(),
            name,
        }
    }

    pub fn add(&self, listener: Box<dyn Fn(&A) + Send + Sync>) {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::from(listener));
    }

    /// Tells each listener of `news`, in the order they came.
    pub fn tell(&self, news: &A) {
        let listeners = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for listener in listeners {
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| listener(news))) {
                let (who, what) = (self.name, panic_text(panic.as_ref()));
                let backtrace = Backtrace::force_capture();
                tracing::error!(target: TARGET, ?backtrace, "{who} failed: {what}");
            }
        }
    }
}
