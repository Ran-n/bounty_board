/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.467416
+ Revised: 	2026/12/16 03:56:12.820052
*/

//! Use case: each player's automatic entry rules, and arming the store events they match (the Python
//! `application/auto_entry_rules.py`).
//!
//! Rules are edited in place on the Players tab ([`AutoEntryRules::add`], [`AutoEntryRules::save`],
//! [`AutoEntryRules::delete`]) or added from a store event ("Enter *name* here every Monday",
//! [`AutoEntryRules::add_habit`]). After a rule changes and after every check, [`AutoEntryRules::apply`] runs on the
//! automatic entries' thread: for each signed-in player with rules, every tracked store event that matches one of
//! them, isn't removed or cancelled, opens for registration later, and the player isn't entered in, armed for or
//! disarmed from by hand, is armed through `AutoEntries::arm`, with the same check of the event as a click. Matches
//! that clash (TCG+'s two-hour slot) keep the more specific rule's, then the earlier. An event that refuses arming
//! (a questionnaire, entries at the store) is logged once and not tried again while the app runs; one TCG+ couldn't
//! be asked about is tried again after [`RETRY_AFTER`].
//!
//! Rules are kept when their player signs out; they arm nothing until the player signs in again. A deleted or
//! changed rule leaves the arms it made.

mod apply;

use crate::TARGET;
use crate::auto_entry_rules::{AutoEntryRule, RuleScope, weekday};
use crate::errors::EntryError;
use crate::ports::{Arming, EntryRules};
use crate::store_entries::{Entering, StoreEntries};
use bounty_board_core::clock::Clock;
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::store_event_kinds::alert_kind;
use bounty_board_players::Players;
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::{StoreEvent, StoreEvents};
use jiff::{SignedDuration, Timestamp};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// How long an event TCG+ couldn't be asked about waits before a rule tries to arm it again.
pub const RETRY_AFTER: SignedDuration = SignedDuration::from_mins(10);

/// `AutoEntries::arm`: (player ID, event ID) → `None` once armed, else why not.
pub type Arm = Arc<dyn Fn(i64, i64) -> Result<Option<Entering>, EntryError> + Send + Sync>;
/// Told after every change of a rule, so the rules are applied again soon.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// What the rules work with.
#[derive(Clone)]
pub struct RuleParts<F> {
    pub entries: Arc<StoreEntries<F>>,
    pub arm: Arm,
    pub changed: Changed,
    pub settings: Arc<dyn SettingsRepository>,
    pub clock: Arc<dyn Clock>,
}

/// Who was asked about which event, and how it went: (player, event) keys.
#[derive(Debug, Default)]
struct Asked {
    /// Arming refused: not tried again while the app runs.
    refused: BTreeSet<(i64, i64)>,
    /// TCG+ couldn't be asked about it, and when.
    failed: BTreeMap<(i64, i64), Timestamp>,
}

/// The players' rules.
pub struct AutoEntryRules<F> {
    uow: F,
    parts: RuleParts<F>,
    asked: Mutex<Asked>,
}

impl<F> AutoEntryRules<F>
where
    F: UnitOfWorkFactory,
    F::Work: Players + StoreEvents + Arming + EntryRules,
{
    pub fn new(uow: F, parts: RuleParts<F>) -> Self {
        Self {
            uow,
            parts,
            asked: Mutex::default(),
        }
    }

    // ------------------------------------------------------------- editing

    pub fn all(&self) -> Result<Vec<AutoEntryRule>, EntryError> {
        Ok(self.uow.begin()?.auto_entry_rules().all()?)
    }

    /// Every store the app knows, by TCG+ organizer ID: what a rule can name.
    pub fn stores(&self) -> Result<BTreeMap<i64, String>, EntryError> {
        Ok(self.uow.begin()?.store_events().store_names()?)
    }

    /// A new rule at the end of the player's: favourite stores, every day, no type yet (so it arms nothing).
    pub fn add(&self, player_id: i64) -> Result<AutoEntryRule, EntryError> {
        let mut work = self.uow.begin()?;
        let rules = work.auto_entry_rules();
        let last = last_position(&rules.all()?, player_id);
        let rule = rules.save(&AutoEntryRule {
            position: last + 1,
            ..AutoEntryRule::new(player_id)
        })?;
        work.commit()?;
        let id = rule.id.unwrap_or_default();
        tracing::info!(target: TARGET, "player {player_id}: automatic entry rule {id} added");
        Ok(rule)
    }

    /// Stores the rule as edited; [`bounty_board_core::store::StoreError::Missing`] when it was deleted meanwhile.
    pub fn save(&self, rule: &AutoEntryRule) -> Result<AutoEntryRule, EntryError> {
        let mut work = self.uow.begin()?;
        let saved = work.auto_entry_rules().save(rule)?;
        work.commit()?;
        let store = rule
            .store_id
            .map_or_else(|| "None".to_owned(), |id| id.to_string());
        tracing::info!(
            target: TARGET,
            "player {}: automatic entry rule {} saved ({}, store {store}, {} day(s), {} type(s))",
            rule.player_id,
            saved.id.unwrap_or_default(),
            rule.scope.as_str(),
            rule.weekdays.len(),
            rule.kinds.len()
        );
        (self.parts.changed)();
        Ok(saved)
    }

    pub fn delete(&self, rule_id: i64) -> Result<(), EntryError> {
        let mut work = self.uow.begin()?;
        work.auto_entry_rules().delete(rule_id)?;
        work.commit()?;
        tracing::info!(target: TARGET, "automatic entry rule {rule_id} deleted");
        (self.parts.changed)();
        Ok(())
    }

    /// Enters the player at this event's store every week on its weekday and of its type: ticks them on the
    /// player's rule for that store, or adds one.
    pub fn add_habit(
        &self,
        player_id: i64,
        event: &StoreEvent,
    ) -> Result<AutoEntryRule, EntryError> {
        let (day, kind) = (weekday(event), alert_kind(&event.kind()).to_owned());
        let rules: Vec<AutoEntryRule> = self
            .all()?
            .into_iter()
            .filter(|r| r.player_id == player_id)
            .collect();
        let own = rules
            .iter()
            .find(|r| r.scope == RuleScope::Store && r.store_id == Some(event.store_id));
        let rule = match own {
            Some(own) => {
                let mut rule = own.clone();
                rule.weekdays.insert(day);
                rule.kinds.insert(kind);
                rule
            }
            None => AutoEntryRule {
                scope: RuleScope::Store,
                store_id: Some(event.store_id),
                weekdays: BTreeSet::from([day]),
                kinds: BTreeSet::from([kind]),
                position: last_position(&rules, player_id) + 1,
                ..AutoEntryRule::new(player_id)
            },
        };
        self.save(&rule)
    }
}

/// The position of the player's last rule; -1 when they have none.
fn last_position(rules: &[AutoEntryRule], player_id: i64) -> i64 {
    rules
        .iter()
        .filter(|r| r.player_id == player_id)
        .map(|r| r.position)
        .max()
        .unwrap_or(-1)
}
