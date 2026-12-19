/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.567791
+ Revised: 	2026/12/16 04:26:14.243999
*/

//! The arms and the rules in memory, keeping what the SQLite repositories keep, and a transaction over them with
//! the players, the store events and the notification log.

use super::locked;
use crate::auto_entries::Armed;
use crate::auto_entry_rules::AutoEntryRule;
use crate::ports::{Arming, AutoEntryRuleStore, AutoEntryStore, EntryRules};
use bounty_board_alerts::testing::MemoryNotificationLog;
use bounty_board_alerts::{NotificationLog, Notifications};
use bounty_board_core::diff::{Diff, Match};
use bounty_board_core::store::{StoreError, UnitOfWork, UnitOfWorkFactory};
use bounty_board_players::testing::MemoryPlayers;
use bounty_board_players::{PlayerStore, Players};
use bounty_board_stores::testing::memory::MemoryStoreEvents;
use bounty_board_stores::{StoreEvent, StoreEventStore, StoreEvents};
use jiff::Timestamp;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The arms, by (player, event).
#[derive(Debug, Clone, Default)]
pub struct MemoryArms {
    arms: BTreeMap<(i64, i64), Timestamp>,
}

impl AutoEntryStore for MemoryArms {
    fn armed(&mut self) -> Result<Vec<Armed>, StoreError> {
        let mut arms: Vec<Armed> = self
            .arms
            .iter()
            .map(|(&(player_id, event_id), &armed_at)| Armed {
                player_id,
                event_id,
                armed_at,
            })
            .collect();
        arms.sort_by_key(|a| (a.armed_at, a.player_id, a.event_id));
        Ok(arms)
    }

    fn arm(&mut self, player_id: i64, event_id: i64, at: Timestamp) -> Result<(), StoreError> {
        self.arms.entry((player_id, event_id)).or_insert(at);
        Ok(())
    }

    fn disarm(&mut self, player_id: i64, event_id: i64) -> Result<(), StoreError> {
        self.arms.remove(&(player_id, event_id));
        Ok(())
    }
}

/// The rules (IDs given in order, never reused) and the events disarmed by hand.
#[derive(Debug, Clone, Default)]
pub struct MemoryRules {
    rules: BTreeMap<i64, AutoEntryRule>,
    last_id: i64,
    skipped: BTreeSet<(i64, i64)>,
}

impl AutoEntryRuleStore for MemoryRules {
    fn all(&mut self) -> Result<Vec<AutoEntryRule>, StoreError> {
        let mut rules: Vec<AutoEntryRule> = self.rules.values().cloned().collect();
        rules.sort_by_key(|r| (r.player_id, r.position, r.id));
        Ok(rules)
    }

    fn save(&mut self, rule: &AutoEntryRule) -> Result<AutoEntryRule, StoreError> {
        let id = match rule.id {
            Some(id) if self.rules.contains_key(&id) => id,
            Some(id) => return Err(StoreError::Missing(format!("no automatic entry rule {id}"))),
            None => {
                self.last_id += 1;
                self.last_id
            }
        };
        let saved = AutoEntryRule {
            id: Some(id),
            ..rule.clone()
        };
        self.rules.insert(id, saved.clone());
        Ok(saved)
    }

    fn delete(&mut self, rule_id: i64) -> Result<(), StoreError> {
        self.rules.remove(&rule_id);
        Ok(())
    }

    fn skip(&mut self, player_id: i64, event_id: i64) -> Result<(), StoreError> {
        self.skipped.insert((player_id, event_id));
        Ok(())
    }

    fn skipped(&mut self) -> Result<BTreeSet<(i64, i64)>, StoreError> {
        Ok(self.skipped.clone())
    }
}

/// Everything the entries keep in the database.
#[derive(Debug, Clone, Default)]
pub struct EntriesState {
    pub players: MemoryPlayers,
    pub store_events: MemoryStoreEvents,
    pub arms: MemoryArms,
    pub rules: MemoryRules,
    /// The alerts the dispatcher logged.
    pub notifications: MemoryNotificationLog,
}

impl EntriesState {
    /// The store events as a search lists them at `now`: new ones added, known ones read again (a cancelled one
    /// with its change), the others left as they are.
    pub fn list(&mut self, events: &[StoreEvent], now: Timestamp) -> Result<(), StoreError> {
        let stored = self.store_events.stored()?;
        let mut diff: Diff<i64, StoreEvent> = Diff::default();
        for event in events {
            match stored.get(&event.id) {
                Some(old) => diff.matched.push(Match {
                    key: event.id,
                    value: event.clone(),
                    changes: bounty_board_stores::store_event_changes(&old.event, event),
                    restored: old.removed,
                }),
                None => diff.added.push(event.clone()),
            }
        }
        self.store_events.apply_diff(&diff, now)
    }
}

/// Runs when a transaction begins (a test's hook).
pub type BeginHook = Arc<dyn Fn() + Send + Sync>;

/// Transactions over an [`EntriesState`]: each work starts from a copy and writes it back on commit. Clones share
/// the state.
#[derive(Clone, Default)]
pub struct EntriesUow {
    shared: Arc<Mutex<EntriesState>>,
    failing: Arc<Mutex<Option<StoreError>>>,
    begun: Arc<AtomicUsize>,
    on_begin: Arc<Mutex<Option<BeginHook>>>,
}

impl EntriesUow {
    /// Changes the committed state directly (seeding a test).
    pub fn update<R>(&self, change: impl FnOnce(&mut EntriesState) -> R) -> R {
        change(&mut locked(&self.shared))
    }

    /// Every transaction begun from now on fails with `error` (`None`: they work again).
    pub fn fail_with(&self, error: Option<StoreError>) {
        *locked(&self.failing) = error;
    }

    /// How many transactions were begun.
    pub fn begun(&self) -> usize {
        self.begun.load(Ordering::SeqCst)
    }

    /// Runs `hook` whenever a transaction begins.
    pub fn on_begin(&self, hook: Option<BeginHook>) {
        *locked(&self.on_begin) = hook;
    }
}

impl UnitOfWorkFactory for EntriesUow {
    type Work = EntriesWork;

    fn begin(&self) -> Result<EntriesWork, StoreError> {
        self.begun.fetch_add(1, Ordering::SeqCst);
        let hook = locked(&self.on_begin).clone();
        if let Some(hook) = hook {
            hook();
        }
        if let Some(error) = locked(&self.failing).clone() {
            return Err(error);
        }
        Ok(EntriesWork {
            state: locked(&self.shared).clone(),
            shared: Arc::clone(&self.shared),
        })
    }
}

/// One transaction of an [`EntriesUow`].
pub struct EntriesWork {
    pub state: EntriesState,
    shared: Arc<Mutex<EntriesState>>,
}

impl UnitOfWork for EntriesWork {
    fn commit(self) -> Result<(), StoreError> {
        *locked(&self.shared) = self.state;
        Ok(())
    }
}

impl Players for EntriesWork {
    fn players(&mut self) -> &mut dyn PlayerStore {
        &mut self.state.players
    }
}

impl StoreEvents for EntriesWork {
    fn store_events(&mut self) -> &mut dyn StoreEventStore {
        &mut self.state.store_events
    }
}

impl Arming for EntriesWork {
    fn auto_entries(&mut self) -> &mut dyn AutoEntryStore {
        &mut self.state.arms
    }
}

impl EntryRules for EntriesWork {
    fn auto_entry_rules(&mut self) -> &mut dyn AutoEntryRuleStore {
        &mut self.state.rules
    }
}

impl Notifications for EntriesWork {
    fn notifications(&mut self) -> &mut dyn NotificationLog {
        &mut self.state.notifications
    }
}
