/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.566957
+ Revised: 	2026/12/19 23:21:45.229145
*/

//! The background lookups: one round runs every lookup side by side, each refreshing the window when it changed
//! something; one round at most at a time (Nominatim allows 1 request/s), and a round asked for while one runs
//! follows it.

use super::worker::{self, Worker};
use super::{Scheduler, SchedulerWork, TARGET};
use crate::bug::caught;
use crate::products::locked;
use bounty_board_core::fan_out::{Plan, fan_out_all};
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{StoreError, UnitOfWorkFactory};
use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a lookup does: called with the stop flag, returns how many things changed (zero: nothing to refresh).
pub type LookupFn = Arc<dyn Fn(&StopSignal) -> Result<usize, StoreError> + Send + Sync>;

/// A named background lookup.
#[derive(Clone)]
pub struct Lookup {
    pub name: String,
    pub run: LookupFn,
}

impl Lookup {
    pub fn new(
        name: &str,
        run: impl Fn(&StopSignal) -> Result<usize, StoreError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.to_owned(),
            run: Arc::new(run),
        }
    }
}

/// The lookups of one round: the scheduler's own three, and those the app adds around them.
pub struct Lookups {
    /// Before its own (the TCG+ entries: one quick call per player).
    pub first: Vec<Lookup>,
    /// Puts new venues on the map.
    pub geocoding: LookupFn,
    /// Reads the ticket pages' prices.
    pub prices: LookupFn,
    /// Saves the prize pictures.
    pub pictures: LookupFn,
    /// After its own (the product pictures).
    pub also: Vec<Lookup>,
}

impl Lookups {
    /// Every lookup, named, in the order they start.
    pub fn in_order(&self) -> Vec<Lookup> {
        let own = [
            ("venue geocoding", &self.geocoding),
            ("ticket prices", &self.prices),
            ("prize pictures", &self.pictures),
        ];
        let own = own.map(|(name, run)| Lookup {
            name: name.to_owned(),
            run: Arc::clone(run),
        });
        [&self.first[..], &own, &self.also].concat()
    }
}

/// How a round runs its lookups: given them, what to do with each, and the plan.
pub(crate) type RunAll = fn(Vec<Lookup>, &(dyn Fn(&Lookup) + Sync), &Plan<'_>);

/// Every lookup side by side.
pub(crate) fn side_by_side(lookups: Vec<Lookup>, one: &(dyn Fn(&Lookup) + Sync), plan: &Plan<'_>) {
    let work = |lookup: &Lookup| -> Result<(), Infallible> {
        one(lookup);
        Ok(())
    };
    fan_out_all(lookups, work, plan);
}

/// The rounds of lookups: whether one runs, whether another was asked for meanwhile, and its thread.
#[derive(Debug)]
struct Rounds {
    running: bool,
    /// Asked for while a round was running: one more round follows it (a check stores new tournaments after the
    /// running round listed its work).
    again: bool,
    thread: Option<Worker>,
    /// How many lookup threads were started.
    started: usize,
    run_all: RunAll,
    /// Widens the window between finding none running and starting one (a test's, to meet the race).
    #[cfg(test)]
    start_delay: Duration,
}

impl Default for Rounds {
    fn default() -> Self {
        Self {
            running: false,
            again: false,
            thread: None,
            started: 0,
            run_all: side_by_side,
            #[cfg(test)]
            start_delay: Duration::ZERO,
        }
    }
}

/// The lookup threads, started from the main thread and the worker's.
#[derive(Debug, Default)]
pub(super) struct LookupRuns(Mutex<Rounds>);

impl LookupRuns {
    /// The running (or last) thread's name and end signal.
    pub fn finished(&self) -> Option<(String, StopSignal)> {
        locked(&self.0)
            .thread
            .as_ref()
            .map(|w| (w.name().to_owned(), w.finished()))
    }

    /// Waits up to `timeout` for the lookups; `true` once none are running.
    pub fn wait(&self, timeout: Duration) -> bool {
        let Some((_, finished)) = self.finished() else {
            return true;
        };
        let done = worker::wait_for(&finished, timeout);
        if done && let Some(thread) = locked(&self.0).thread.as_mut() {
            thread.reap();
        }
        done
    }
}

impl<F> Scheduler<F>
where
    F: UnitOfWorkFactory + 'static,
    F::Work: SchedulerWork,
{
    /// How many lookup threads were started.
    #[cfg(test)]
    pub(crate) fn lookup_threads(&self) -> usize {
        locked(&self.lookups.0).started
    }

    /// Every round from now on runs its lookups with `run_all`.
    #[cfg(test)]
    pub(crate) fn run_lookups_with(&self, run_all: RunAll) {
        locked(&self.lookups.0).run_all = run_all;
    }

    /// Every start from now on waits `delay` between finding no round running and starting one.
    #[cfg(test)]
    pub(crate) fn delay_lookup_starts(&self, delay: Duration) {
        locked(&self.lookups.0).start_delay = delay;
    }

    /// Starts a round of lookups, or asks for one more when one is running.
    pub(crate) fn start_lookups(self: &Arc<Self>) {
        if !(self.parts.allowed)() {
            return;
        }
        // check and start as one step: two lookup threads would break Nominatim's 1 request/s
        let mut rounds = locked(&self.lookups.0);
        if rounds.running {
            rounds.again = true;
            return;
        }
        #[cfg(test)]
        std::thread::sleep(rounds.start_delay);
        let me = Arc::clone(self);
        match Worker::spawn("bounty-board-lookups", move || me.lookup_rounds()) {
            Ok(thread) => {
                rounds.running = true;
                rounds.thread = Some(thread);
                rounds.started += 1;
            }
            Err(error) => {
                tracing::error!(target: TARGET, "the background lookups could not start: {error}");
            }
        }
    }

    /// Rounds until none is asked for; a round that crashes outright is logged and blocks no later one.
    fn lookup_rounds(&self) {
        let ran = caught(|| {
            loop {
                self.round();
                // asked again and ending are one step: no request falls between
                let mut rounds = locked(&self.lookups.0);
                if !rounds.again || self.stop.is_set() {
                    rounds.running = false;
                    return;
                }
                rounds.again = false;
            }
        });
        if let Err(bug) = ran {
            tracing::error!(target: TARGET, "the background lookups crashed: {bug}");
            locked(&self.lookups.0).running = false;
        }
    }

    /// Every lookup, side by side.
    fn round(&self) {
        let lookups = self.parts.lookups.in_order();
        let plan = Plan::new(lookups.len(), "bounty-board-lookup").stopped_by(&self.stop);
        let run_all = locked(&self.lookups.0).run_all;
        run_all(lookups, &|lookup| self.look_up(lookup), &plan);
    }

    /// One lookup: it refreshes the window when it changed something; its failure is logged and leaves the others
    /// running.
    fn look_up(&self, lookup: &Lookup) {
        let failure = match caught(|| (lookup.run)(&self.stop)) {
            Ok(Ok(0)) => return,
            Ok(Ok(_)) => return self.notify(),
            Ok(Err(error)) => error.to_string(),
            Err(bug) => bug.0,
        };
        tracing::error!(target: TARGET, "{} failed: {failure}", lookup.name);
    }
}
