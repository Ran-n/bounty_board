/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:56:59.928418
+ Revised: 	2026/12/15 13:51:29.431381
*/

//! Independent pieces of work (pages, pictures, ticket pages, background lookups) run side by side on a bounded
//! set of threads instead of one after another.
//!
//! [`fan_out`] hands the caller each item's [`Outcome`] in the items' own order, as soon as it and the ones before
//! it are done, so callers keep their order (alerts, problems) and still store results as they come. A failure
//! stays with its item, a bug (a panic in the work) included: the others still run and their outcomes still come,
//! and the caller decides which failures are expected and what a bug means. Once the stop is
//! set, items not yet started are skipped and the outcomes end after the ones already running. A caller that
//! leaves the outcomes early still waits for the queued items, so one failure never cancels the others.
//!
//! The worker threads log to the subscriber of the thread that started them.

mod worker;

use crate::stop::StopSignal;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Mutex, mpsc},
    thread,
};
use worker::Worker;
#[cfg(test)]
pub(crate) use worker::report_lost;

const TARGET: &str = "bounty_board::fan_out";

/// How a fan-out runs: at most `workers` at once, threads named after `name`, honouring `stop` when given.
#[derive(Debug, Clone, Copy)]
pub struct Plan<'a> {
    pub workers: usize,
    pub name: &'a str,
    pub stop: Option<&'a StopSignal>,
}

impl<'a> Plan<'a> {
    /// `workers` threads at most, named `<name>_<n>`, never stopped.
    pub fn new(workers: usize, name: &'a str) -> Self {
        Self {
            workers,
            name,
            stop: None,
        }
    }

    /// The same plan, whose items not yet started are skipped once `stop` is set.
    pub fn stopped_by(self, stop: &'a StopSignal) -> Self {
        Self {
            stop: Some(stop),
            ..self
        }
    }
}

/// Why an item's work gave no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure<E> {
    /// The work's own failure.
    Error(E),
    /// A bug: the work panicked, saying this (Python's unexpected exception, kept with its item too).
    Bug(String),
}

/// One item and what its work gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<T, R, E> {
    pub item: T,
    pub result: Result<R, Failure<E>>,
}

impl<T, R, E> Outcome<T, R, E> {
    /// The value, when the work succeeded.
    pub fn value(&self) -> Option<&R> {
        self.result.as_ref().ok()
    }

    /// The work's own failure, when it failed with one.
    pub fn error(&self) -> Option<&E> {
        match &self.result {
            Err(Failure::Error(error)) => Some(error),
            _ => None,
        }
    }

    /// What the work said when it panicked.
    pub fn bug(&self) -> Option<&str> {
        match &self.result {
            Err(Failure::Bug(text)) => Some(text),
            _ => None,
        }
    }

    /// The value, or the work's own failure; a bug is raised again here, on the caller's thread (Python's
    /// `Outcome.result()` raising the kept exception).
    pub fn into_result(self) -> Result<R, E> {
        match self.result {
            Ok(value) => Ok(value),
            Err(Failure::Error(error)) => Err(error),
            Err(Failure::Bug(text)) => panic!("{text}"),
        }
    }
}

/// `work` for a fan-out over jobs that take no argument (several sources read at once).
pub fn call<R, F: Fn() -> R>(job: &F) -> R {
    job()
}

/// What a worker sends back: the item's place, the item, and its result (`None`: skipped, the stop was set).
pub(crate) type Done<T, R, E> = (usize, T, Option<Worked<R, E>>);

/// What the work on one item gave.
type Worked<R, E> = Result<R, Failure<E>>;

/// The outcomes of a fan-out, in the items' order.
pub struct Outcomes<'a, T, R, E> {
    received: mpsc::Receiver<Done<T, R, E>>,
    waiting: BTreeMap<usize, (T, Option<Worked<R, E>>)>,
    next: usize,
    total: usize,
    name: &'a str,
}

impl<T, R, E> Iterator for Outcomes<'_, T, R, E> {
    type Item = Outcome<T, R, E>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next == self.total {
            return None;
        }
        let (item, result) = loop {
            if let Some(done) = self.waiting.remove(&self.next) {
                break done;
            }
            // Every worker sends each item it takes (a panic in the work included), so this always gets one.
            let (at, item, result) = self.received.recv().ok()?;
            self.waiting.insert(at, (item, result));
        };
        let Some(result) = result else {
            tracing::debug!(
                target: TARGET,
                "{}: stopped with {} of {} item(s) done",
                self.name, self.next, self.total
            );
            self.next = self.total;
            return None;
        };
        self.next += 1;
        Some(Outcome { item, result })
    }
}

/// Runs `work` on every item with at most `plan.workers` at once, and gives `body` the outcomes in the items'
/// order; returns what `body` returns, once every queued item has run (or skipped itself).
pub fn fan_out<T, R, E, X>(
    items: Vec<T>,
    work: impl Fn(&T) -> Result<R, E> + Sync,
    plan: &Plan<'_>,
    body: impl FnOnce(&mut Outcomes<'_, T, R, E>) -> X,
) -> X
where
    T: Send,
    R: Send,
    E: Send,
{
    let total = items.len();
    let queue = Mutex::new(items.into_iter().enumerate().collect::<VecDeque<_>>());
    let (send, received) = mpsc::channel();
    let mut outcomes = Outcomes {
        received,
        waiting: BTreeMap::new(),
        next: 0,
        total,
        name: plan.name,
    };
    if total == 0 {
        return body(&mut outcomes);
    }
    let worker = Worker {
        queue: &queue,
        work: &work,
        stop: plan.stop,
        name: plan.name,
    };
    thread::scope(|scope| {
        if worker.spawn(scope, plan.workers.clamp(1, total), &send) == 0 {
            worker.run(&send); // no thread would start: the work is done here, one item after another
        }
        drop(send);
        body(&mut outcomes)
    })
}

/// Every outcome, in the items' order (a fan-out whose caller wants them all).
pub fn fan_out_all<T, R, E>(
    items: Vec<T>,
    work: impl Fn(&T) -> Result<R, E> + Sync,
    plan: &Plan<'_>,
) -> Vec<Outcome<T, R, E>>
where
    T: Send,
    R: Send,
    E: Send,
{
    fan_out(items, work, plan, |outcomes| outcomes.collect())
}
