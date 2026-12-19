/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.267869
+ Revised: 	2026/12/16 03:56:12.590978
*/

//! A player's automatic entry rules: which store events arm them by themselves (the Python
//! `domain/auto_entry_rules.py`).
//!
//! A rule is a place (one store, the favourite stores, or within the alert radius), weekdays and event types; an
//! event matches when it is at that place, on one of those days and of one of those types. Days are the event's own,
//! in the store's time zone (`StoreEvent::starts_at` is in it), never the PC's. Types are kept as types, never as a
//! series, so a new season of a type ("CS27-28 Store Championship …") matches the same rule with nothing to do; a
//! type the app doesn't know yet counts as "Other", as for alerts.
//!
//! TCG+ takes one entry per two-hour slot: when two matches clash, the one from the more specific rule wins (one
//! store, then favourites, then the radius), then the earlier start.

use crate::conditions::CLASH_WINDOW;
use bounty_board_core::store_event_kinds::alert_kind;
use bounty_board_settings::StoreEventSettings;
use bounty_board_stores::StoreEvent;
use std::collections::BTreeSet;

/// Monday (0) to Sunday (6), as Python's `datetime.weekday` counts them.
pub fn all_days() -> BTreeSet<u8> {
    (0..7).collect()
}

/// The event's weekday in its store's own time zone, Monday 0 to Sunday 6.
pub fn weekday(event: &StoreEvent) -> u8 {
    event
        .starts_at
        .weekday()
        .to_monday_zero_offset()
        .unsigned_abs()
}

/// Where a rule's events are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum RuleScope {
    /// One store.
    Store,
    /// The favourite stores.
    #[default]
    Favourites,
    /// Within the alert radius.
    Radius,
}

impl RuleScope {
    pub const ALL: [Self; 3] = [Self::Store, Self::Favourites, Self::Radius];

    /// As the Python enum's value, which the database keeps.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Store => "store",
            Self::Favourites => "favourites",
            Self::Radius => "radius",
        }
    }

    /// The scope a stored value names.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.as_str() == value)
    }
}

/// One rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoEntryRule {
    pub player_id: i64,
    pub scope: RuleScope,
    /// Only with [`RuleScope::Store`].
    pub store_id: Option<i64>,
    pub weekdays: BTreeSet<u8>,
    /// Event types as the alert settings list them (`ALL_STORE_EVENT_KINDS`).
    pub kinds: BTreeSet<String>,
    pub id: Option<i64>,
    /// Order on the player's card.
    pub position: i64,
}

impl AutoEntryRule {
    /// A new rule of the player's: favourite stores, every day, no type yet (so it matches nothing).
    pub fn new(player_id: i64) -> Self {
        Self {
            player_id,
            scope: RuleScope::Favourites,
            store_id: None,
            weekdays: all_days(),
            kinds: BTreeSet::new(),
            id: None,
            position: 0,
        }
    }

    /// Whether it can match anything: at least one day and one type ticked, and a store when it names one.
    pub fn ready(&self) -> bool {
        !self.weekdays.is_empty()
            && !self.kinds.is_empty()
            && (self.scope != RuleScope::Store || self.store_id.is_some_and(|id| id != 0))
    }
}

/// Whether the rule matches the event, `distance_km` away from home.
pub fn rule_matches(
    rule: &AutoEntryRule,
    event: &StoreEvent,
    stores: &StoreEventSettings,
    distance_km: Option<f64>,
) -> bool {
    if !rule.ready()
        || !rule.weekdays.contains(&weekday(event))
        || !rule.kinds.contains(alert_kind(&event.kind()))
    {
        return false;
    }
    match rule.scope {
        RuleScope::Store => rule.store_id == Some(event.store_id),
        RuleScope::Favourites => stores.favourite_stores.contains(&event.store_id),
        RuleScope::Radius => stores.near_enough(event.store_id, distance_km),
    }
}

/// Which rule's match wins a clash: the lower, the more specific.
pub fn specificity(rule: &AutoEntryRule) -> u8 {
    match rule.scope {
        RuleScope::Store => 0,
        RuleScope::Favourites => 1,
        RuleScope::Radius => 2,
    }
}

/// Whether `event` starts within TCG+'s two-hour slot of any of `others` (itself excepted).
pub fn clashes<'e>(event: &StoreEvent, others: impl IntoIterator<Item = &'e StoreEvent>) -> bool {
    let start = event.starts_at.timestamp();
    others.into_iter().any(|other| {
        other.id != event.id
            && other.starts_at.timestamp().duration_since(start).abs() <= CLASH_WINDOW
    })
}

/// A store event a player's rule matches, with how specific that rule is.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub event: StoreEvent,
    pub rank: u8,
}

/// The matches to arm: the most specific first, then the earliest, each kept only when it doesn't clash with one
/// kept before it or with `taken` (events the player is armed for or entered in already).
pub fn pick(mut matches: Vec<Match>, taken: &[StoreEvent]) -> Vec<StoreEvent> {
    matches.sort_by_key(|m| (m.rank, m.event.starts_at.timestamp(), m.event.id));
    let mut busy: Vec<StoreEvent> = taken.to_vec();
    let mut kept = Vec::new();
    for found in matches {
        if !clashes(&found.event, &busy) {
            busy.push(found.event.clone());
            kept.push(found.event);
        }
    }
    kept
}
