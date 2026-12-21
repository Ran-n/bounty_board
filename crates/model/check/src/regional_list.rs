/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:58:21.613641
+ Revised: 	2026/12/21 03:07:57.876969
*/

//! What the Tournaments tab lists by, as the user left it: the search, the region and type chips, past and removed, the
//! distance and who is going; and which panels its cards leave open (the Python app's `ui/views/regionals.py`, its
//! parts that draw nothing). The chips' and distances' own rules are `bounty_board_events::tournament_list`'s.

use crate::board::RegionalView;
use crate::board_filters::{RegionalFilter, filter_regionals};
use crate::list_controls::PlayerFilter;
use bounty_board_core::option_filter::OptionFilter;
use bounty_board_core::words::remembered;
use bounty_board_events::tournament_list::{RegionChoice, distance_in_force, offered_distance};
use bounty_board_settings::view_state::RegionalFilters;
use jiff::civil::Date;
use std::collections::BTreeSet;

/// The tab's filters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegionalList {
    /// As typed: it filters at each letter, and is saved when the field is left.
    pub query: String,
    pub regions: RegionChoice,
    pub types: OptionFilter,
    pub going: PlayerFilter,
    /// Kept while it is greyed out for want of a home.
    pub distance: i64,
    pub show_past: bool,
    pub show_removed: bool,
}

impl RegionalList {
    /// As they were left.
    pub fn new(saved: &RegionalFilters) -> Self {
        Self {
            query: saved.query.clone(),
            regions: RegionChoice::new(saved.regions.as_deref()),
            types: OptionFilter::new(saved.types.as_deref()),
            going: PlayerFilter::new(&saved.going),
            distance: offered_distance(saved.max_distance_km),
            show_past: saved.show_past,
            show_removed: saved.show_removed,
        }
    }

    /// Copies them into `saved`, the open cards left as they are.
    pub fn save_into(&self, saved: &mut RegionalFilters) {
        self.query.clone_into(&mut saved.query);
        saved.regions = self.regions.saved();
        saved.types = self.types.saved();
        self.going.value().clone_into(&mut saved.going);
        saved.max_distance_km = self.distance;
        saved.show_past = self.show_past;
        saved.show_removed = self.show_removed;
    }

    /// What of `views` they let through, with `home` to measure from; nothing while no region is picked.
    pub fn shown<T>(
        &self,
        views: &[RegionalView],
        home: Option<T>,
        today: Date,
    ) -> Vec<RegionalView> {
        let regions = self.regions.picked();
        if regions.is_empty() {
            return Vec::new();
        }
        let types = self.types.selected().into_iter().map(str::to_owned);
        let filter = RegionalFilter {
            regions,
            query: self.query.clone(),
            types: types.collect(),
            show_past: self.show_past,
            show_removed: self.show_removed,
            max_distance_km: Some(distance_in_force(self.distance, home)),
            going: self.going.picked(),
        };
        filter_regionals(views, &filter, today)
    }
}

/// The cards' parts left open: change histories, prize tables and players' strips, by tournament.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenCards {
    pub history: BTreeSet<i64>,
    /// As the panels last told.
    pub prizes: BTreeSet<i64>,
    pub players: BTreeSet<i64>,
}

impl OpenCards {
    /// As they were left.
    pub fn new(saved: &RegionalFilters) -> Self {
        let set = |ids: &[i64]| ids.iter().copied().collect();
        Self {
            history: set(&saved.expanded),
            prizes: set(&saved.prizes_open),
            players: set(&saved.players_open),
        }
    }

    /// Copies them into `saved`: those of tournaments that still exist (`existing`), or all while none were read.
    pub fn save_into(&self, saved: &mut RegionalFilters, existing: Option<&BTreeSet<i64>>) {
        let kept = |ids: &BTreeSet<i64>| remembered(ids.iter().copied(), existing);
        saved.expanded = kept(&self.history);
        saved.prizes_open = kept(&self.prizes);
        saved.players_open = kept(&self.players);
    }
}
