/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 20:24:17.615376
+ Revised: 	2026/12/15 20:24:17.615376
*/

//! In-memory fakes of this crate's ports (`tests/fakes.py`'s part for the alerts), for the tests of this crate and
//! the crates above it (feature `test-support`): a channel that records what it sends, the notification log, the
//! TCG+ entries, and a state with the events, prizes, players and log for
//! `bounty_board_events::testing::MemoryUow`.

mod log;
mod notifier;

pub use log::MemoryNotificationLog;
pub use notifier::{FakeNotifier, Hook};

use crate::log::{NotificationLog, Notifications};
use crate::player_alerts::EntryLookup;
use bounty_board_events::testing::{
    EventsState, HasEvents, HasPrizes, MemoryEventStore, MemoryPrizeStore, MemoryWork,
};
use bounty_board_players::testing::{HasPlayers, MemoryPlayers};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A state that holds the notification log.
pub trait HasNotifications {
    fn notification_log(&mut self) -> &mut MemoryNotificationLog;
}

impl<S: HasNotifications> Notifications for MemoryWork<S> {
    fn notifications(&mut self) -> &mut dyn NotificationLog {
        self.state.notification_log()
    }
}

/// The events, prizes, players and notification log, what this crate's use cases need.
#[derive(Debug, Clone, Default)]
pub struct AlertsState {
    pub events: EventsState,
    pub players: MemoryPlayers,
    pub notifications: MemoryNotificationLog,
}

impl HasEvents for AlertsState {
    fn event_store(&mut self) -> &mut MemoryEventStore {
        &mut self.events.events
    }
}

impl HasPrizes for AlertsState {
    fn prize_store(&mut self) -> &mut MemoryPrizeStore {
        &mut self.events.prizes
    }
}

impl HasPlayers for AlertsState {
    fn player_store(&mut self) -> &mut MemoryPlayers {
        &mut self.players
    }
}

impl HasNotifications for AlertsState {
    fn notification_log(&mut self) -> &mut MemoryNotificationLog {
        &mut self.notifications
    }
}

/// The store events each player is entered in on TCG+ (a player missing is not known); a lookup can be made to
/// fail with a bug (a panic), as a broken entries cache would.
#[derive(Default)]
pub struct FakeEntries {
    entered: Mutex<BTreeMap<i64, BTreeSet<i64>>>,
    broken: Mutex<Option<String>>,
}

impl FakeEntries {
    /// The player is entered in exactly `events`.
    pub fn enter(&self, player_id: i64, events: &[i64]) {
        locked(&self.entered).insert(player_id, events.iter().copied().collect());
    }

    /// Every lookup from now on panics with `bug`.
    pub fn break_with(&self, bug: &str) {
        *locked(&self.broken) = Some(bug.to_owned());
    }
}

impl EntryLookup for FakeEntries {
    fn entered(&self, player_id: i64, event_id: i64) -> Option<bool> {
        if let Some(bug) = locked(&self.broken).clone() {
            panic!("{bug}");
        }
        locked(&self.entered)
            .get(&player_id)
            .map(|events| events.contains(&event_id))
    }
}
