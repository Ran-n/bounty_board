/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.825110
+ Revised: 	2026/12/23 15:00:13.898301
*/

//! Background worker: checks the site every N hours (sooner after a failure, and at start-up when an upgrade left
//! something never read: prizes, products), sends timed alerts every minute, and after each check looks things up
//! in the background, all lookups side by side so a slow one (ticket pages) holds back no other: the user's TCG+
//! entries (one quick call per player), new venues on the map, ticket prices, local copies of prize pictures and
//! product pictures ([`SchedulerParts::lookups`]). Each refreshes the window as soon as it is done. The product
//! list can also be read on its own, when asked ([`Scheduler::trigger_products_check`]), and so can the store
//! events near home ([`Scheduler::trigger_stores_check`]: the Stores tab's radius was widened). After each
//! iteration it asks whether a new version of the app is out, when that is due, so the event check is never
//! delayed.
//!
//! Runs on its own thread; [`Scheduler::stop`] ends it (and the lookup thread) cleanly. Listeners are called
//! whenever data may have changed, from the worker thread or a lookup's, one call at a time.

mod lookups;
mod state;
mod worker;

#[cfg(test)]
pub(crate) use lookups::side_by_side;
pub use lookups::{Lookup, LookupFn, Lookups};
pub use state::Trouble;
pub use worker::Worker;

use crate::bug::{Bug, caught, traced};
use crate::check_site::SiteCheck;
use crate::outlet::{AlertOutlet, TimedSource};
use crate::problem::Problem;
use crate::source_update::SourceRefresh;
use bounty_board_core::clock::Clock;
use bounty_board_core::failures::Source;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{Runs, StoreError, UnitOfWorkFactory};
use bounty_board_events::{Events, Prizes};
use bounty_board_products::Products;
use bounty_board_settings::SettingsRepository;
use bounty_board_update::UpdateChecker;
use jiff::{SignedDuration, Timestamp};
use lookups::LookupRuns;
pub(crate) use state::State;
use std::error::Error;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TARGET: &str = "bounty_board::scheduler";

/// How soon a failed check is tried again.
pub const RETRY_AFTER_FAILURE: SignedDuration = SignedDuration::from_mins(15);
/// How often the worker wakes.
pub const TICK: Duration = Duration::from_secs(60);

/// How long the closing app waits for each of the scheduler's threads ([`Scheduler::stop`]).
pub const STOP_TIMEOUT: Duration = Duration::from_secs(10);

/// Port: the new-version check, asked after each iteration that finds it due, licensed or not. Its failure is
/// kept in its own status, never in the header.
pub trait VersionCheck: Send + Sync {
    fn due(&self, now: Timestamp) -> bool;

    fn check(&self);
}

impl VersionCheck for UpdateChecker {
    fn due(&self, now: Timestamp) -> bool {
        UpdateChecker::due(self, now)
    }

    fn check(&self) {
        UpdateChecker::check(self);
    }
}

/// Whether the app may work now (it is licensed).
pub type Allowed = Arc<dyn Fn() -> bool + Send + Sync>;
/// Told whenever data may have changed.
pub type Listener = Arc<dyn Fn() + Send + Sync>;
/// One iteration of the worker.
pub(crate) type Iteration<F> =
    Arc<dyn Fn(&Arc<Scheduler<F>>) -> Result<(), StoreError> + Send + Sync>;

/// The app may always work: no licence asked.
pub fn always() -> Allowed {
    Arc::new(|| true)
}

/// What the scheduler is built from.
pub struct SchedulerParts {
    pub check: Arc<dyn SiteCheck>,
    pub timed: Arc<dyn TimedSource>,
    pub outlet: Arc<dyn AlertOutlet>,
    pub products: Arc<dyn SourceRefresh>,
    pub stores: Arc<dyn SourceRefresh>,
    /// The background lookups.
    pub lookups: Lookups,
    pub settings: Arc<dyn SettingsRepository>,
    pub clock: Arc<dyn Clock>,
    /// While it says no, the worker checks nothing, sends nothing and starts no lookups; [`Scheduler::resume`]
    /// starts them once it says yes again.
    pub allowed: Allowed,
    pub updates: Option<Arc<dyn VersionCheck>>,
    pub tick: Duration,
}

/// A unit of work with what the scheduler reads.
pub trait SchedulerWork: Runs + Events + Prizes + Products {}

impl<W: Runs + Events + Prizes + Products> SchedulerWork for W {}

/// The background worker.
pub struct Scheduler<F> {
    uow: F,
    parts: SchedulerParts,
    stop: StopSignal,
    wake: StopSignal,
    state: Mutex<State>,
    /// Lookups finish side by side: listeners are called one at a time, and never while one is added.
    listeners: Mutex<Vec<Listener>>,
    worker: Mutex<Option<Worker>>,
    lookups: LookupRuns,
}

/// Something that reads a source on its own and shows it while it does.
#[derive(Debug, Clone, Copy)]
enum Alone {
    Products,
    Stores,
}

impl Alone {
    /// Its "being read" flag.
    fn flag(self, checking: &mut state::Checking) -> &mut bool {
        match self {
            Self::Products => &mut checking.products,
            Self::Stores => &mut checking.stores,
        }
    }
}

impl<F> Scheduler<F>
where
    F: UnitOfWorkFactory + 'static,
    F::Work: SchedulerWork,
{
    pub fn new(uow: F, parts: SchedulerParts) -> Self {
        Self {
            uow,
            parts,
            stop: StopSignal::new(),
            wake: StopSignal::new(),
            state: Mutex::default(),
            listeners: Mutex::default(),
            worker: Mutex::default(),
            lookups: LookupRuns::default(),
        }
    }

    pub fn subscribe(&self, listener: impl Fn() + Send + Sync + 'static) {
        crate::products::locked(&self.listeners).push(Arc::new(listener));
    }

    pub(crate) fn state(&self) -> std::sync::MutexGuard<'_, State> {
        crate::products::locked(&self.state)
    }

    /// A full check is running.
    pub fn checking(&self) -> bool {
        self.state().checking.all
    }

    /// The product list is being read on its own.
    pub fn checking_products(&self) -> bool {
        self.state().checking.products
    }

    /// The store events are being searched on their own.
    pub fn checking_stores(&self) -> bool {
        self.state().checking.stores
    }

    /// What is wrong now, for the header: each problem stays until the thing that failed works again.
    pub fn last_error(&self) -> String {
        self.state().last_error()
    }

    /// Starts the worker (checking at once when an upgrade left prizes or products never read) and the lookups
    /// left over from a previous session.
    pub fn start(self: &Arc<Self>) -> Result<(), StoreError> {
        if self.missing_prizes()? {
            tracing::info!(target: TARGET, "Regionals stored without prizes (upgraded database); checking now");
            self.state().forced.check = true;
        } else if self.products_never_read()? {
            tracing::info!(
                target: TARGET,
                "checked before but the product list was never read (upgraded database); checking now"
            );
            self.state().forced.check = true;
        }
        self.start_with(Arc::new(|s: &Arc<Self>| s.run_once()))
    }

    /// Starts the worker running iterations with `once`, and the lookups left over.
    pub(crate) fn start_with(self: &Arc<Self>, once: Iteration<F>) -> Result<(), StoreError> {
        let me = Arc::clone(self);
        match Worker::spawn("bounty-board-scheduler", move || me.run_loop(once.as_ref())) {
            Ok(worker) => *crate::products::locked(&self.worker) = Some(worker),
            Err(error) => {
                tracing::error!(target: TARGET, "the scheduler could not start: {error}");
                return Err(StoreError::Failed(format!("the scheduler thread: {error}")));
            }
        }
        self.start_lookups();
        tracing::info!(target: TARGET, "scheduler started");
        Ok(())
    }

    /// The app may work again (just licensed): runs what is due now, and the lookups left over.
    pub fn resume(self: &Arc<Self>) {
        self.wake.set();
        self.start_lookups();
    }

    /// A check asked for by hand: shown as running at once, not when the worker wakes. Said before the worker is
    /// asked, so a check that ends at once has the last word.
    pub fn check_now(&self) {
        self.state().checking.all = true;
        self.trigger_check();
    }

    pub fn trigger_check(&self) {
        self.state().forced.check = true;
        self.wake.set();
    }

    /// Reads the product list now, without the rest of a check.
    pub fn trigger_products_check(&self) {
        let mut state = self.state();
        state.forced.products = true;
        state.checking.products = true; // shown at once, not when the worker wakes
        drop(state);
        self.wake.set();
    }

    /// Searches the store events near home now, without the rest of a check.
    pub fn trigger_stores_check(&self) {
        let mut state = self.state();
        state.forced.stores = true;
        state.checking.stores = true; // shown at once, not when the worker wakes
        drop(state);
        self.wake.set();
    }

    /// Ends the worker and the lookups, waiting up to `timeout` for each (the app: [`STOP_TIMEOUT`]).
    pub fn stop(&self, timeout: Duration) {
        self.stop.set();
        self.wake.set();
        let worker = crate::products::locked(&self.worker)
            .as_ref()
            .map(|w| (w.name().to_owned(), w.finished()));
        let threads = [worker, self.lookups.finished()];
        for (name, finished) in threads.into_iter().flatten() {
            if !worker::wait_for(&finished, timeout) {
                let seconds = timeout.as_secs_f64();
                tracing::error!(target: TARGET, "thread {name} did not stop within {seconds:.0}s");
            }
        }
        if let Some(worker) = crate::products::locked(&self.worker).as_mut() {
            worker.reap();
        }
        tracing::info!(target: TARGET, "scheduler stopped");
    }

    /// Whether the worker was woken and has not run since.
    #[cfg(test)]
    pub(crate) fn woken(&self) -> bool {
        self.wake.is_set()
    }

    /// Takes `worker` as its own thread (a test's thread that will not stop).
    #[cfg(test)]
    pub(crate) fn adopt_worker(&self, worker: Worker) {
        *crate::products::locked(&self.worker) = Some(worker);
    }

    /// Says stop without waiting for anything.
    #[cfg(test)]
    pub(crate) fn halt(&self) {
        self.stop.set();
    }

    /// Waits for the background lookups to finish; `true` once none are running.
    pub fn wait_for_lookups(&self, timeout: Duration) -> bool {
        self.lookups.wait(timeout)
    }

    /// Whether a check is due: none yet, or the interval since the last one has passed (15 minutes after a
    /// failed one).
    pub fn check_due(&self) -> Result<bool, StoreError> {
        let now = self.parts.clock.now();
        let crashed = self.state().failed_check_at;
        if crashed.is_some_and(|at| now.duration_since(at).abs() < RETRY_AFTER_FAILURE) {
            return Ok(false); // only when the crashed check could not even close its run as failed
        }
        let last = self.uow.begin()?.runs().last()?;
        let Some((started_at, outcome)) = last.and_then(|r| r.outcome.map(|o| (r.started_at, o)))
        else {
            return Ok(true);
        };
        let hours = self.parts.settings.current().check_interval_hours.max(1);
        let wait = if outcome.ok {
            SignedDuration::from_hours(hours)
        } else {
            RETRY_AFTER_FAILURE
        };
        let since = now.duration_since(started_at);
        // The last check is in the future when the PC's clock was set back: waiting for it could take months.
        Ok(since >= wait || since <= -RETRY_AFTER_FAILURE)
    }

    /// Tournaments are listed but no prizes are stored at all: data from before prizes were read. One page
    /// without a prize table (a festival page) is normal and doesn't count.
    pub(crate) fn missing_prizes(&self) -> Result<bool, StoreError> {
        let mut work = self.uow.begin()?;
        let tracked = work.events().regionals()?;
        let prizes = work.prizes().all()?;
        let none = prizes.values().all(Vec::is_empty);
        Ok(none && tracked.iter().any(|t| t.removed_at.is_none()))
    }

    /// A check has run but no product list is stored: a database from before products were read, which would
    /// otherwise show an empty Products tab until the next check is due.
    pub(crate) fn products_never_read(&self) -> Result<bool, StoreError> {
        let mut work = self.uow.begin()?;
        Ok(work.runs().last_successful()?.is_some() && work.products().last_read()?.is_none())
    }

    /// One iteration: a check if due (or requested), otherwise timed alerts; nothing while the app may not work
    /// (a requested check waits for it). Then the new-version check, when it is due, also when the work failed: the new
    /// version may be what mends it.
    pub fn run_once(self: &Arc<Self>) -> Result<(), StoreError> {
        let worked = self.run_work();
        self.check_updates();
        worked
    }

    fn check_updates(&self) {
        if let Some(updates) = &self.parts.updates
            && updates.due(self.parts.clock.now())
        {
            updates.check();
            self.notify();
        }
    }

    fn run_work(self: &Arc<Self>) -> Result<(), StoreError> {
        if !(self.parts.allowed)() {
            return Ok(());
        }
        if self.state().forced.check || traced("reading the last check", self.check_due())? {
            self.state().forced = state::Forced::default(); // a full check does them all
            self.run_check();
            return Ok(());
        }
        let forced = self.state().forced;
        if forced.products || forced.stores {
            if forced.products {
                self.state().forced.products = false;
                traced("reading the product list", self.run_alone(Alone::Products))?;
            }
            if forced.stores {
                self.state().forced.stores = false;
                traced("searching the store events", self.run_alone(Alone::Stores))?;
            }
            return Ok(());
        }
        let due = traced("looking for timed alerts", self.parts.timed.due())?;
        if !due.is_empty() {
            traced("sending the timed alerts", self.parts.outlet.dispatch(due))?;
            self.notify();
        }
        Ok(())
    }

    /// Runs iterations with `once` until stopped, keeping the worker alive through any failure (logged and shown
    /// in the header).
    pub(crate) fn run_loop(self: &Arc<Self>, once: &dyn Fn(&Arc<Self>) -> Result<(), StoreError>) {
        while !self.stop.is_set() {
            let failure = match caught(|| once(self)) {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(crashed(error)),
                Err(bug) => Some(crashed(bug)),
            };
            if let Some(failure) = &failure {
                tracing::error!(target: TARGET, "scheduler iteration failed: {failure}");
            }
            let changed = self.set_error(Trouble::Iteration, failure);
            if changed {
                self.notify();
            }
            self.wake.wait(self.parts.tick);
            self.wake.clear();
        }
    }

    fn run_check(self: &Arc<Self>) {
        self.state().checking.all = true;
        self.notify();
        let ran = caught(|| self.parts.check.run());
        let crash = match ran {
            Ok(Ok(report)) => {
                let mut state = self.state();
                state.failed_check_at = None;
                // A full check reads every source: each one's header error is set from this check, or cleared.
                let check = report.check_problem.filter(|_| !report.outcome.ok);
                state.set_error(Trouble::Check, check);
                state.set_error(Trouble::Stores, report.stores_problem);
                state.set_error(Trouble::Products, report.products_problem);
                None
            }
            Ok(Err(error)) => Some(crashed(error)),
            Err(bug) => Some(crashed(bug)),
        };
        let crashed = crash.is_some();
        if let Some(crash) = crash {
            // its run is closed as failed unless that failed too: the back-off is kept here
            tracing::error!(target: TARGET, "scheduled check crashed: {crash}");
            self.state().failed_check_at = Some(self.parts.clock.now());
            self.set_error(Trouble::Check, Some(crash));
        }
        self.state().checking = state::Checking::default(); // requested ones served too
        self.notify();
        if !crashed {
            self.start_lookups();
        }
    }

    /// Reads one source on its own, showing it while it does; its problem goes to the header.
    fn run_alone(&self, alone: Alone) -> Result<(), StoreError> {
        let (source, trouble) = match alone {
            Alone::Products => (&self.parts.products, Trouble::Products),
            Alone::Stores => (&self.parts.stores, Trouble::Stores),
        };
        *alone.flag(&mut self.state().checking) = true;
        self.notify();
        let read = catch_unwind(AssertUnwindSafe(|| -> Result<(), StoreError> {
            let update = source.update()?;
            if !update.alerts.is_empty() {
                self.parts.outlet.dispatch(update.alerts)?;
            }
            self.set_error(trouble, update.problem);
            Ok(())
        }));
        *alone.flag(&mut self.state().checking) = false;
        self.notify();
        read.unwrap_or_else(|panic| resume_unwind(panic))
    }

    /// Sets (or, with none, clears) what `source` has wrong; whether the header's text changed.
    pub(crate) fn set_error(&self, source: Trouble, problem: Option<Problem>) -> bool {
        self.state().set_error(source, problem)
    }

    /// Tells every listener, one at a time; one that fails is logged and the others are still told.
    pub(crate) fn notify(&self) {
        let listeners = crate::products::locked(&self.listeners);
        for listener in listeners.iter() {
            if let Err(Bug(bug)) = caught(|| listener()) {
                tracing::error!(target: TARGET, "scheduler listener failed: {bug}");
            }
        }
    }
}

/// A check or an iteration that failed outright (the database, or a bug), for the header.
fn crashed(failure: impl Error + Send + Sync + 'static) -> Problem {
    Problem::new(failure, Source::OfficialSite)
}
