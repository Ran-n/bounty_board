/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 10:02:43.488479
+ Revised: 	2026/12/21 10:54:37.075730
*/

//! The app's database, read beside the running app, as Python's desktop tests read theirs (`tests/desktop/app_data.py`):
//! what a check stored, and whether it finished well.

use bounty_board::{composition::Uow, paths::DataFolder};
use bounty_board_core::store::{DataCounts, Runs, Stats, UnitOfWorkFactory};
use bounty_board_events::Events;
use std::path::Path;

/// The database in the data folder `home`, opened beside the app.
fn database(home: &Path) -> Uow {
    let folder = DataFolder::at(home.to_owned()).expect("the app's data folder");
    Uow::open(folder.database()).expect("the app's database, opened beside it")
}

/// Which was the latest check that went well: none before the first.
pub fn last_good_check(home: &Path) -> Option<i64> {
    let mut work = database(home).begin().expect("a read of the database");
    let run = work.runs().last_successful().expect("the check log");
    run.map(|run| run.id)
}

/// How many tournaments `organizer` holds in the database.
pub fn tournaments_of(home: &Path, organizer: &str) -> usize {
    let mut work = database(home).begin().expect("a read of the database");
    let all = work.events().regionals().expect("the tournaments");
    all.iter()
        .filter(|tracked| tracked.regional.organizer == organizer)
        .count()
}

/// How much the database holds.
pub fn counts(home: &Path) -> DataCounts {
    let mut work = database(home).begin().expect("a read of the database");
    work.stats().counts().expect("the counts")
}
