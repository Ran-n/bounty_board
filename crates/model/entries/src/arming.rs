/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.214737
+ Revised: 	2026/12/23 15:00:14.921527
*/

//! Use case: enter armed players in a store event the moment its registration opens on Bandai TCG+ (the Python
//! `application/auto_entries.py`).
//!
//! Clicking a player's "⏰" chip arms them ([`AutoEntries::arm`]): the event's conditions are read first, and an
//! event the app couldn't enter them in at the opening (a questionnaire to answer, entries taken at the store, a step
//! only the TCG+ site does) is refused then, not at the opening. Arms live in the database, so they survive a
//! restart; the chips read them from memory ([`AutoEntries::armed`]), kept in step after every change.
//!
//! A thread of its own ([`THREAD`]) runs the passes over the arms ([`AutoEntryTimer`]: warm-up, firing, dropping)
//! when they are due, and looks at the wall clock at least every [`MAX_SLEEP`], so a sleep of the PC can't make it
//! miss an opening.

mod thread;

use crate::TARGET;
use crate::alert_sink::AlertSink;
use crate::auto_entries::{MAX_SLEEP, WARM_UP, arm_refusal};
use crate::conditions::entry_blocker;
use crate::errors::EntryError;
use crate::ports::{Arming, EntryRules};
use crate::store_entries::{Entering, StoreEntries, locked};
use crate::timer::{Allowed, AutoEntryTimer, Sleep, TimerParts};
use bounty_board_core::clock::Clock;
use bounty_board_core::panics::panic_text;
use bounty_board_core::stop::StopSignal;
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_players::Players;
use bounty_board_stores::StoreEvents;
use jiff::{SignedDuration, Timestamp};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// The automatic entries' thread.
pub const THREAD: &str = "bounty-board-auto-entry";
/// The rules aren't applied this close to an armed opening: their TCG+ calls must not hold up the entries.
pub const RULES_QUIET: SignedDuration = SignedDuration::from_secs(WARM_UP.as_secs() + 60);

/// Arms the rules match: how many were armed (`AutoEntryRules::apply`).
pub type ApplyRules = Box<dyn Fn() -> Result<usize, EntryError> + Send + Sync>;
/// Told (on the timer's thread) after arms fired or were dropped.
pub type Listener = Box<dyn Fn() + Send + Sync>;

/// A [`Listener`] as kept: copied out before it is called, so it may subscribe another.
type SharedListener = Arc<dyn Fn() + Send + Sync>;
/// [`ApplyRules`] as kept: copied out before they run, so they may be replaced meanwhile.
type SharedRules = Arc<dyn Fn() -> Result<usize, EntryError> + Send + Sync>;

/// What the automatic entries work with.
#[derive(Clone)]
pub struct AutoEntryParts<F> {
    pub entries: Arc<StoreEntries<F>>,
    pub alerts: Arc<dyn AlertSink>,
    pub clock: Arc<dyn Clock>,
}

/// The arms, the timer and its thread.
pub struct AutoEntries<F> {
    uow: F,
    entries: Arc<StoreEntries<F>>,
    clock: Arc<dyn Clock>,
    stop: StopSignal,
    wake: StopSignal,
    timer: Mutex<AutoEntryTimer<F>>,
    thread: Mutex<Option<(JoinHandle<()>, std::sync::mpsc::Receiver<()>)>>,
    listeners: Mutex<Vec<SharedListener>>,
    rules: Mutex<Option<SharedRules>>,
    rules_due: StopSignal,
    allowed: Allowed,
    /// Per event, the players armed: what the chips show, read without waiting on the database.
    armed: Mutex<BTreeMap<i64, BTreeSet<i64>>>,
    /// The longest wait between passes ([`MAX_SLEEP`]; shorter in the tests).
    pub(crate) max_sleep: SignedDuration,
}

impl<F> AutoEntries<F>
where
    F: UnitOfWorkFactory + Clone,
    F::Work: Players + StoreEvents + Arming + EntryRules,
{
    /// The automatic entries, always allowed, waiting between tries on their own stop. Reads the arms now, before
    /// any view asks: the interface never waits on the database.
    pub fn new(uow: F, parts: AutoEntryParts<F>) -> Result<Self, EntryError> {
        Self::with(uow, parts, Arc::new(|| true), None)
    }

    /// As [`AutoEntries::new`], working only while `allowed` says so (the app is licensed), and waiting between
    /// tries with `sleep` (whether the app is stopping meanwhile) instead of the thread's own stop.
    pub fn with(
        uow: F,
        parts: AutoEntryParts<F>,
        allowed: Allowed,
        sleep: Option<Sleep>,
    ) -> Result<Self, EntryError> {
        let stop = StopSignal::new();
        let waiting = stop.clone();
        let sleep = sleep.unwrap_or_else(|| Arc::new(move |pause| waiting.wait(pause)));
        let timer = AutoEntryTimer::new(TimerParts {
            uow: uow.clone(),
            entries: Arc::clone(&parts.entries),
            alerts: parts.alerts,
            clock: Arc::clone(&parts.clock),
            allowed: Arc::clone(&allowed),
            sleep,
            stopping: stop.clone(),
        });
        let rules_due = StopSignal::new();
        rules_due.set(); // once at start: events listed while the app was closed
        let this = Self {
            uow,
            entries: parts.entries,
            clock: parts.clock,
            stop,
            wake: StopSignal::new(),
            timer: Mutex::new(timer),
            thread: Mutex::new(None),
            listeners: Mutex::default(),
            rules: Mutex::new(None),
            rules_due,
            allowed,
            armed: Mutex::default(),
            max_sleep: MAX_SLEEP,
        };
        this.reload()?;
        Ok(this)
    }

    /// The players armed for the event, as last read.
    pub fn armed(&self, event_id: i64) -> BTreeSet<i64> {
        locked(&self.armed)
            .get(&event_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Told (from the timer's thread) after arms fired or were dropped.
    pub fn subscribe(&self, listener: Listener) {
        locked(&self.listeners).push(Arc::from(listener));
    }

    /// A click on a player's "⏰" chip: `None` once armed, else why not. When TCG+ says registration has opened
    /// already, the player is entered now instead (as a click on "+ name", questionnaire included).
    pub fn arm(&self, player_id: i64, event_id: i64) -> Result<Option<Entering>, EntryError> {
        let conditions = self.entries.warm_up(player_id, event_id)?;
        let Some(blocked) = entry_blocker(&conditions, self.clock.now()) else {
            tracing::info!(target: TARGET, "player {player_id}, TCG+ event {event_id}: registration is open already; entering now");
            return self.entries.enter(player_id, event_id).map(Some);
        };
        if let Some(refusal) = arm_refusal(&conditions, &blocked) {
            tracing::info!(target: TARGET, "player {player_id} not armed for TCG+ event {event_id}: {}", refusal.outcome);
            return Ok(Some(Entering::Done(refusal)));
        }
        let mut work = self.uow.begin()?;
        work.auto_entries()
            .arm(player_id, event_id, self.clock.now())?;
        work.commit()?;
        let opens = conditions
            .opens_at
            .map_or_else(|| "None".to_owned(), |at| at.to_string());
        tracing::info!(target: TARGET, "player {player_id} armed for TCG+ event {event_id} (opens {opens})");
        self.changed()?;
        Ok(None)
    }

    /// A click on an armed chip: disarmed, and no rule arms the player for this event again.
    pub fn disarm(&self, player_id: i64, event_id: i64) -> Result<(), EntryError> {
        let mut work = self.uow.begin()?;
        work.auto_entries().disarm(player_id, event_id)?;
        work.auto_entry_rules().skip(player_id, event_id)?;
        work.commit()?;
        tracing::info!(target: TARGET, "player {player_id} disarmed for TCG+ event {event_id}");
        self.changed()
    }

    /// Arms what the players' rules match (`AutoEntryRules::apply`) on this thread whenever [`Self::rules_due`].
    pub fn follow_rules(&self, apply: ApplyRules) {
        *locked(&self.rules) = Some(Arc::from(apply));
    }

    /// A rule changed or a check ended: the rules are applied on the next pass.
    pub fn rules_due(&self) {
        self.rules_due.set();
        self.wake.set();
    }

    /// One pass over every arm (the thread's work, callable on its own); when the next is due.
    pub fn tick(&self) -> Result<Timestamp, EntryError> {
        let (next_at, changed) = locked(&self.timer).tick()?;
        if changed {
            self.reload()?;
            self.tell();
        }
        Ok(next_at)
    }

    /// Applies the rules when due, unless an armed opening is close (they wait until it's past) or the app isn't
    /// licensed (they wait until it is).
    pub(crate) fn apply_rules(&self) {
        // called without the lock: a slow TCG+ pass must not hold up a `follow_rules` meanwhile
        let Some(apply) = locked(&self.rules).clone() else {
            return;
        };
        if !self.rules_due.is_set() || !(self.allowed)() {
            return;
        }
        let due = locked(&self.timer).next_due;
        if due.is_some_and(|due| due.duration_since(self.clock.now()) < RULES_QUIET) {
            return;
        }
        self.rules_due.clear();
        // the next change or check tries again; the entries already armed still fire
        let armed = match catch_unwind(AssertUnwindSafe(|| apply())) {
            Ok(Ok(armed)) => armed,
            Ok(Err(error)) => {
                tracing::error!(target: TARGET, "applying the automatic entry rules failed: {error}");
                return;
            }
            Err(panic) => {
                tracing::error!(target: TARGET, "applying the automatic entry rules failed: {}", panic_text(&*panic));
                return;
            }
        };
        if armed > 0 {
            if let Err(error) = self.reload() {
                tracing::error!(target: TARGET, "reading the arms failed: {error}");
            }
            self.tell();
        }
    }

    /// An arm was added or removed here: the chips and the timer's plan follow.
    fn changed(&self) -> Result<(), EntryError> {
        self.reload()?;
        self.wake.set();
        Ok(())
    }

    fn reload(&self) -> Result<(), EntryError> {
        let arms = self.uow.begin()?.auto_entries().armed()?;
        let mut found: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        for a in arms {
            found.entry(a.event_id).or_default().insert(a.player_id);
        }
        *locked(&self.armed) = found;
        Ok(())
    }

    fn tell(&self) {
        // called without the lock: a listener may subscribe another
        let listeners = locked(&self.listeners).clone();
        for listener in listeners {
            // one listener's bug must not stop the others hearing
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| listener())) {
                tracing::error!(target: TARGET, "an automatic entry listener failed: {}", panic_text(&*panic));
            }
        }
    }
}
