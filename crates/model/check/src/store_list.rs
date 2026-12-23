/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:35.593375
+ Revised: 	2026/12/21 02:15:35.593375
*/

//! What the Stores tab shows: the store events its filters let through, by day, a store's own page, and what the tab
//! says when nothing is shown (the Python app's `ui/views/stores.py`, without the drawing). How each of it is worded is
//! in [`StoreWords`]; the radius slider is [`RadiusSlider`].

mod badges;
mod radius;
mod rows;
mod words;

pub use badges::{Label, Look};
pub use radius::{RADIUS_STEPS_KM, RadiusSlider, radius_steps, searches_again};
pub use rows::{
    StoreRow, StoreSummary, by_day, list_rows, store_events, store_rows, store_summary,
};
pub use words::{AlertNote, StoreWords, alert_note};

use crate::board::StoreEventView;
use bounty_board_core::option_filter::OptionFilter;
use bounty_board_core::store_event_kinds::store_event_kinds;
use bounty_board_core::text::{casefold, strip};
use bounty_board_core::words::remembered;
use bounty_board_settings::Settings;
use bounty_board_settings::view_state::StoreFilters;
use jiff::Timestamp;
use std::collections::{BTreeSet, HashMap};

use crate::list_controls::PlayerFilter;

/// Whether any of these players is entered in the event: the entries' memory, which the tab hands in.
pub type Entered<'a> = &'a dyn Fn(i64, &BTreeSet<i64>) -> bool;

/// What the tab filters by, which store's page is open and whose history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreList {
    pub query: String,
    pub favourites_only: bool,
    pub show_past: bool,
    pub types: OptionFilter,
    pub registered: PlayerFilter,
    /// The store whose page is shown instead of the list.
    pub open_store: Option<i64>,
    /// The events whose change history is open.
    pub history_open: BTreeSet<i64>,
}

/// Why nothing is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nothing {
    /// Store events are turned off in Settings.
    Off,
    NeedsHome,
    /// None stored within this many km.
    NoneWithin(i64),
    /// The other filters leave some, but none with these players registered.
    NobodyRegistered,
    NoMatch,
}

impl StoreList {
    /// As it was left.
    pub fn new(saved: &StoreFilters) -> Self {
        Self {
            query: saved.query.clone(),
            favourites_only: saved.favourites_only,
            show_past: saved.show_past,
            types: OptionFilter::new(saved.types.as_deref()),
            registered: PlayerFilter::new(&saved.registered),
            open_store: saved.open_store,
            history_open: saved.history_open.iter().copied().collect(),
        }
    }

    /// Put what the tab remembers in `saved`, the rest of it left as it is. The histories of events no longer
    /// `listed` are dropped, once the tab has read them.
    pub fn save_into(&self, saved: &mut StoreFilters, listed: Option<&BTreeSet<i64>>) {
        saved.query.clone_from(&self.query);
        saved.favourites_only = self.favourites_only;
        saved.show_past = self.show_past;
        saved.types = self.types.saved();
        saved.open_store = self.open_store;
        self.registered.value().clone_into(&mut saved.registered);
        saved.history_open = remembered(self.history_open.iter().copied(), listed);
    }

    /// Offer the types of `views` in the menu.
    pub fn offer_types_of(&mut self, views: &[StoreEventView]) {
        let kinds: Vec<String> = views.iter().map(|view| view.event.kind()).collect();
        let kinds = store_event_kinds(kinds.iter().map(String::as_str));
        self.types.set_options(kinds);
    }

    /// Open or close the history of an event.
    pub fn toggle_history(&mut self, event_id: i64) {
        if !self.history_open.remove(&event_id) {
            self.history_open.insert(event_id);
        }
    }

    /// The events every filter lets through, in their order.
    pub fn shown<'v>(
        &self,
        views: &'v [StoreEventView],
        now: Timestamp,
        entered: Entered<'_>,
    ) -> Vec<&'v StoreEventView> {
        let players = self.registered.picked();
        let passing = self.passing(views, now, (players.as_ref(), entered));
        self.of_types(passing)
    }

    /// How many events of each type the other filters leave, for the type menu.
    pub fn type_counts(
        &self,
        views: &[StoreEventView],
        now: Timestamp,
        entered: Entered<'_>,
    ) -> HashMap<String, usize> {
        let mut counts: HashMap<String, usize> = self
            .types
            .options()
            .iter()
            .map(|kind| (kind.clone(), 0))
            .collect();
        let players = self.registered.picked();
        for view in self.passing(views, now, (players.as_ref(), entered)) {
            *counts.entry(view.event.kind()).or_default() += 1;
        }
        counts
    }

    /// Why nothing is shown, with `settings` as they are and `km` the radius listed.
    pub fn nothing_shown(
        &self,
        (views, now): (&[StoreEventView], Timestamp),
        entered: Entered<'_>,
        (settings, km): (&Settings, i64),
    ) -> Nothing {
        if !settings.stores.enabled {
            return Nothing::Off;
        }
        if !settings.home.is_set() {
            return Nothing::NeedsHome;
        }
        if views.is_empty() {
            return Nothing::NoneWithin(km);
        }
        let without = || self.of_types(self.passing(views, now, (None, entered)));
        if self.registered.picked().is_some() && !without().is_empty() {
            return Nothing::NobodyRegistered;
        }
        Nothing::NoMatch
    }

    /// The events the search, "Favourites only", "Show past" and the registered filter (as `players`) let through.
    fn passing<'v>(
        &self,
        views: &'v [StoreEventView],
        now: Timestamp,
        (players, entered): (Option<&BTreeSet<i64>>, Entered<'_>),
    ) -> Vec<&'v StoreEventView> {
        let needle = casefold(strip(&self.query));
        let searched = |view: &StoreEventView| {
            let event = &view.event;
            let text = format!(
                "{} {} {} {}",
                event.store_name,
                event.address,
                event.series,
                event.kind()
            );
            needle.is_empty() || casefold(&text).contains(&needle)
        };
        let keeps = |view: &&StoreEventView| {
            (self.show_past || !view.is_past(now))
                && (!self.favourites_only || view.favourite)
                && searched(view)
                && players.is_none_or(|players| entered(view.event.id, players))
        };
        views.iter().filter(keeps).collect()
    }

    fn of_types<'v>(&self, views: Vec<&'v StoreEventView>) -> Vec<&'v StoreEventView> {
        let kinds = self.types.selected();
        let picked = |view: &&StoreEventView| kinds.contains(&view.event.kind().as_str());
        views.into_iter().filter(picked).collect()
    }
}
