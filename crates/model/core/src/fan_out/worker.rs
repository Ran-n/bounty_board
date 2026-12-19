/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:04:05.949772
+ Revised: 	2026/12/15 13:51:29.466602
*/

//! The worker threads of a fan-out: each takes the next item off the shared queue until none is left, runs the
//! work on it (or skips it once the stop is set), and sends back its place, the item and what the work gave; a
//! panic in the work is caught and sent as the item's bug, so the worker goes on with the next item.

use super::{Done, Failure, TARGET};
use crate::{panics::panic_text, stop::StopSignal};
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Mutex, PoisonError, mpsc},
    thread,
};

/// What each worker thread shares: the queue of items, the work, and the stop.
pub(super) struct Worker<'a, T, W> {
    pub queue: &'a Mutex<VecDeque<(usize, T)>>,
    pub work: &'a W,
    pub stop: Option<&'a StopSignal>,
    pub name: &'a str,
}

impl<T: Send, W> Worker<'_, T, W> {
    /// Starts `count` threads named after the fan-out, logging to this thread's subscriber; returns how many
    /// started.
    pub fn spawn<'scope, R: Send + 'scope, E: Send + 'scope>(
        &'scope self,
        scope: &'scope thread::Scope<'scope, '_>,
        count: usize,
        send: &mpsc::Sender<Done<T, R, E>>,
    ) -> usize
    where
        W: Fn(&T) -> Result<R, E> + Sync,
    {
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let mut started = 0;
        for n in 0..count {
            let (send, dispatch) = (send.clone(), dispatch.clone());
            let spawned = thread::Builder::new()
                .name(format!("{}_{n}", self.name))
                .spawn_scoped(scope, move || {
                    tracing::dispatcher::with_default(&dispatch, || self.run(&send));
                });
            let failed = |error: &std::io::Error| tracing::error!(target: TARGET, "{}: no worker thread: {error}", self.name);
            started += usize::from(spawned.inspect_err(failed).is_ok());
        }
        started
    }

    pub fn run<R, E>(&self, send: &mpsc::Sender<Done<T, R, E>>)
    where
        W: Fn(&T) -> Result<R, E>,
    {
        loop {
            let next = self
                .queue
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front();
            let Some((at, item)) = next else {
                return;
            };
            let result = if self.stop.is_some_and(StopSignal::is_set) {
                None
            } else {
                Some(self.attempt(&item))
            };
            // The outcomes outlive every worker (the scope ends first), so what is sent always arrives; a caller
            // that left them early just never reads it, and the queued items still run.
            report_lost(send.send((at, item, result)), at, self.name);
        }
    }
}

impl<T, W> Worker<'_, T, W> {
    /// The work on one item; a panic in it becomes the item's bug.
    fn attempt<R, E>(&self, item: &T) -> Result<R, Failure<E>>
    where
        W: Fn(&T) -> Result<R, E>,
    {
        match catch_unwind(AssertUnwindSafe(|| (self.work)(item))) {
            Ok(result) => result.map_err(Failure::Error),
            Err(panic) => Err(Failure::Bug(panic_text(panic.as_ref()).to_owned())),
        }
    }
}

/// Logs an outcome (of the item at `at`) that had nobody to go to.
pub(crate) fn report_lost<X>(sent: Result<(), mpsc::SendError<X>>, at: usize, name: &str) {
    if sent.is_err() {
        tracing::error!(target: TARGET, "{name}: the outcome of item {at} had nobody to go to");
    }
}
