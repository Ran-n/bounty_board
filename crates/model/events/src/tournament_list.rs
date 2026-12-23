/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 01:39:36.149845
+ Revised: 	2026/12/23 15:00:18.632174
*/

//! What the Tournaments tab lists by beside the filter itself (`bounty_board_check::RegionalFilter`): the distances it
//! offers, which region chips are picked, and what a calendar export saves (the Python app's `ui/views/regionals.py`
//! and `ui/calendar_export.py`, their parts that draw nothing).

use bounty_board_core::option_filter::Toggle;
use std::collections::BTreeSet;

/// The distances the filter offers, in km; 0 is any distance.
pub const DISTANCES: [i64; 6] = [0, 100, 250, 500, 1000, 2000];

/// The distance the filter shows as picked: the saved one, or any distance when that one is not offered.
pub fn offered_distance(saved: i64) -> i64 {
    if DISTANCES.contains(&saved) { saved } else { 0 }
}

/// The distance limit in force: none while there is no `home` to measure from, whatever is picked (which stays saved,
/// and greyed out, until there is one).
pub fn distance_in_force<T>(picked: i64, home: Option<T>) -> i64 {
    home.map_or(0, |_| picked)
}

/// The region chips: "All" and one per region the tournaments are in. Until a chip is first clicked (nothing saved),
/// the regions followed in Settings are picked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegionChoice {
    /// `None` until the regions on offer are known, when nothing was saved.
    picked: Option<BTreeSet<String>>,
    offered: Vec<String>,
}

impl RegionChoice {
    /// The regions as saved; `None` when no chip was ever clicked.
    pub fn new(saved: Option<&[String]>) -> Self {
        Self {
            picked: saved.map(|regions| regions.iter().cloned().collect()),
            offered: Vec::new(),
        }
    }

    /// The regions on offer now, in their order. The first time, with nothing saved, those `followed` lets through
    /// are picked; none on offer yet (before the first check) leaves that for when there are.
    pub fn offer(&mut self, regions: Vec<String>, followed: impl Fn(&str) -> bool) {
        if self.picked.is_none() && !regions.is_empty() {
            let followed = regions.iter().filter(|region| followed(region));
            self.picked = Some(followed.cloned().collect());
        }
        self.offered = regions;
    }

    pub fn offered(&self) -> &[String] {
        &self.offered
    }

    /// A click on a chip: "All" picks every region on offer, or none when they all were; a region flips. "All" before
    /// the regions are known, with nothing saved, changes nothing: the followed ones are still to be picked.
    pub fn toggle(&mut self, toggle: Toggle<'_>) {
        let picked = match toggle {
            Toggle::All if self.picked.is_none() => return,
            Toggle::All if self.everything_picked() => BTreeSet::new(),
            Toggle::All => self.offered.iter().cloned().collect(),
            Toggle::Option(region) => {
                let mut picked = self.picked.take().unwrap_or_default();
                if !picked.remove(region) {
                    picked.insert(region.to_owned());
                }
                picked
            }
        };
        self.picked = Some(picked);
    }

    /// Whether the chip is drawn picked: "All" while every region on offer is, and nothing else.
    pub fn is_on(&self, toggle: Toggle<'_>) -> bool {
        match toggle {
            Toggle::All => self.everything_picked(),
            Toggle::Option(region) => self
                .picked
                .as_ref()
                .is_some_and(|picked| picked.contains(region)),
        }
    }

    fn everything_picked(&self) -> bool {
        let offered: BTreeSet<&str> = self.offered.iter().map(String::as_str).collect();
        let picked = self.picked.iter().flatten().map(String::as_str);
        offered == picked.collect()
    }

    /// The regions picked; none shows no tournament.
    pub fn picked(&self) -> BTreeSet<String> {
        self.picked.clone().unwrap_or_default()
    }

    /// What to remember, in order: `None` while nothing was ever picked.
    pub fn saved(&self) -> Option<Vec<String>> {
        self.picked
            .as_ref()
            .map(|picked| picked.iter().cloned().collect())
    }
}

/// What "Export .ics" or a card's "Add to calendar" saves: the dated tournaments of those listed, in a file named
/// for one or for many.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarExport<T> {
    /// What the save dialog offers: `tournament.ics` for one tournament, else `tournaments.ics`.
    pub file_name: &'static str,
    /// Those of them with dates, which alone go in a calendar.
    pub dated: Vec<T>,
}

impl<T> CalendarExport<T> {
    /// The export of `listed`, of which `has_dates` tells the dated ones.
    pub fn of(listed: Vec<T>, has_dates: impl Fn(&T) -> bool) -> Self {
        let file_name = if listed.len() == 1 {
            "tournament.ics"
        } else {
            "tournaments.ics"
        };
        Self {
            file_name,
            dated: listed.into_iter().filter(|item| has_dates(item)).collect(),
        }
    }

    /// Nothing to save: then the user is told so, without being asked where.
    pub fn is_empty(&self) -> bool {
        self.dated.is_empty()
    }
}
