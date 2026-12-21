/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.250142
+ Revised: 	2026/12/21 04:09:13.139587
*/

//! The tournaments, the saved players and who goes where, in memory.

use crate::TournamentsData;
use bounty_board_check::{RegionalView, board::DatedChange};
use bounty_board_core::{
    events::TOURNAMENT_TYPES, stop::StopSignal, store::StoreError, testing::start,
};
use bounty_board_events::calendar::{CalendarEntry, CalendarError, build_calendar};
use bounty_board_players::{Going, Player, PlayerError};
use bounty_board_settings::KNOWN_REGIONS;
use bounty_board_ui_shared::tournament::GoingData;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the tab reads; a read on the thread the window runs on fails the test.
pub struct FakeTournaments {
    views: Mutex<Vec<RegionalView>>,
    players: Mutex<Vec<Player>>,
    /// Who goes where, by (tournament, player).
    going: Mutex<BTreeSet<(i64, i64)>>,
    changes: Mutex<BTreeMap<i64, Vec<DatedChange>>>,
    /// How many times the tournaments were read.
    pub reads: Mutex<usize>,
    /// The calendars asked for, by the IDs in each.
    pub calendars: Mutex<Vec<Vec<i64>>>,
    /// While set, every read waits until it is (up to 20 s).
    hold: Mutex<Option<StopSignal>>,
    /// While set, reading the tournaments (alone) waits until it is (up to 20 s).
    read_hold: Mutex<Option<StopSignal>>,
    /// How many times the tournaments were asked for, held reads included.
    asked: Mutex<usize>,
    broken: Mutex<bool>,
    window: thread::ThreadId,
}

impl FakeTournaments {
    /// `views`, and who goes to them.
    pub(super) fn new(views: Vec<RegionalView>) -> Self {
        let going = views
            .iter()
            .flat_map(|view| view.going.iter().map(|player| (view.id, *player)));
        Self {
            going: Mutex::new(going.collect()),
            views: Mutex::new(views),
            players: Mutex::default(),
            changes: Mutex::default(),
            reads: Mutex::default(),
            calendars: Mutex::default(),
            hold: Mutex::default(),
            read_hold: Mutex::default(),
            asked: Mutex::default(),
            broken: Mutex::new(false),
            window: thread::current().id(),
        }
    }

    pub fn returns(&self, views: Vec<RegionalView>) {
        *locked(&self.views) = views;
    }

    pub fn players_are(&self, players: Vec<Player>) {
        *locked(&self.players) = players;
    }

    pub fn changed(&self, regional_id: i64, changes: Vec<DatedChange>) {
        locked(&self.changes).insert(regional_id, changes);
    }

    /// Who goes where now.
    pub fn going(&self) -> BTreeSet<(i64, i64)> {
        locked(&self.going).clone()
    }

    /// Holds every read until the signal is set.
    pub fn hold(&self) -> StopSignal {
        let hold = StopSignal::new();
        *locked(&self.hold) = Some(hold.clone());
        hold
    }

    /// Every read fails from now on, as a locked database would.
    /// Every read of the tournaments waits until the signal returned is set; writes don't.
    pub fn hold_reads(&self) -> StopSignal {
        let hold = StopSignal::new();
        *locked(&self.read_hold) = Some(hold.clone());
        hold
    }

    /// How many times the tournaments were asked for, held reads included.
    pub fn asked(&self) -> usize {
        *locked(&self.asked)
    }

    pub fn break_down(&self) {
        *locked(&self.broken) = true;
    }

    pub fn reads(&self) -> usize {
        *locked(&self.reads)
    }

    fn called(&self) -> Result<(), StoreError> {
        assert_ne!(
            thread::current().id(),
            self.window,
            "called on the UI thread"
        );
        let hold = locked(&self.hold).clone();
        if let Some(hold) = hold {
            hold.wait(Duration::from_secs(20));
        }
        if *locked(&self.broken) {
            return Err(StoreError::Failed("database is locked".to_owned()));
        }
        Ok(())
    }
}

/// `names` in the order of `known`, then any others alphabetically, as the board orders them.
fn known_first<'a>(names: impl Iterator<Item = &'a str>, known: &[&str]) -> Vec<String> {
    let seen: BTreeSet<&str> = names.filter(|name| !name.is_empty()).collect();
    let first = known.iter().filter(|name| seen.contains(*name)).copied();
    let rest = seen.iter().filter(|name| !known.contains(name)).copied();
    first.chain(rest).map(str::to_owned).collect()
}

impl TournamentsData for FakeTournaments {
    fn regionals(&self) -> Result<Vec<RegionalView>, StoreError> {
        *locked(&self.asked) += 1;
        let hold = locked(&self.read_hold).clone();
        if let Some(hold) = hold {
            hold.wait(Duration::from_secs(20));
        }
        self.called()?;
        *locked(&self.reads) += 1;
        let going = self.going();
        let mut views = locked(&self.views).clone();
        for view in &mut views {
            view.going = going
                .iter()
                .filter(|(id, _)| *id == view.id)
                .map(|(_, player)| *player)
                .collect();
        }
        Ok(views)
    }

    fn changes(&self, regional_id: i64) -> Result<Vec<DatedChange>, StoreError> {
        self.called()?;
        Ok(locked(&self.changes)
            .get(&regional_id)
            .cloned()
            .unwrap_or_default())
    }

    fn players(&self) -> Result<Vec<Player>, PlayerError> {
        self.called()?;
        Ok(locked(&self.players).clone())
    }

    fn regions(&self, views: &[RegionalView]) -> Vec<String> {
        known_first(
            views.iter().map(|view| view.regional.region.as_str()),
            &KNOWN_REGIONS,
        )
    }

    fn tournament_types(&self, views: &[RegionalView]) -> Vec<String> {
        known_first(
            views.iter().map(|view| view.tournament.as_str()),
            &TOURNAMENT_TYPES,
        )
    }

    fn calendar(&self, views: &[RegionalView]) -> Result<String, CalendarError> {
        assert_ne!(
            thread::current().id(),
            self.window,
            "built on the UI thread"
        );
        let hold = locked(&self.hold).clone();
        if let Some(hold) = hold {
            hold.wait(Duration::from_secs(20));
        }
        locked(&self.calendars).push(views.iter().map(|view| view.id).collect());
        // as the board writes it
        let entry = |view: &RegionalView| {
            let span = view.span?;
            Some(CalendarEntry {
                uid: format!("regional-{}@bounty_board", view.id),
                start: span.start,
                end: span.end,
                summary: format!("{} - {}", view.tournament, view.city()),
                location: view.regional.venue.clone(),
                description: format!("Organizer: {}", view.regional.organizer),
                url: view.regional.link.clone(),
            })
        };
        let entries: Vec<CalendarEntry> = views.iter().filter_map(entry).collect();
        build_calendar(&entries, start())
    }
}

impl GoingData for FakeTournaments {
    fn set_going(&self, regional_id: i64, player_id: i64, going: Going) -> Result<(), PlayerError> {
        self.called()?;
        let mut all = locked(&self.going);
        match going {
            Going::Yes => all.insert((regional_id, player_id)),
            Going::No => all.remove(&(regional_id, player_id)),
        };
        Ok(())
    }
}
