/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:17.253569
+ Revised: 	2026/12/16 04:46:17.253569
*/

//! The unit of work itself: its connections, its transaction, how it ends.

use super::players::named;
use super::{Scratch, ok};
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_players::ports::Players;
use tracing::Level;

#[test]
fn test_leaving_a_unit_of_work_twice_is_harmless() {
    // A commit ends the work, and dropping it afterwards (its second way out) changes nothing.
    let scratch = Scratch::new();
    let mut work = scratch.work();
    ok(work.players().save(&named("Ana")));
    let (committed, logged) = logs_at(Level::WARN, || work.commit());
    assert!(committed.is_ok() && logged.is_empty(), "{logged}");
    assert_eq!(ok(scratch.work().players().all()).len(), 1);
}

#[test]
fn lifecycle_units_of_work_at_once_each_have_their_own_connection() {
    let scratch = Scratch::new();
    let mut works: Vec<_> = (0..7).map(|_| scratch.work()).collect();
    ok(works[0].players().save(&named("Ana")));
    // Another work reads what was committed, never the first one's write in progress.
    assert!(ok(works[1].players().all()).is_empty());
    let first = works.remove(0);
    ok(first.commit());
    assert_eq!(ok(works[0].players().all()).len(), 1);
    drop(works); // more than are kept idle: the rest close
    assert_eq!(ok(scratch.work().players().all()).len(), 1);
}

#[test]
fn regression_a_work_that_cannot_roll_back_closes_its_connection() {
    let scratch = Scratch::new();
    let mut work = scratch.work();
    ok(work.players().save(&named("Ana")));
    // The transaction ends behind the work's back: its rollback has nothing to roll back and fails.
    work.connection_mut()
        .execute_batch("COMMIT")
        .unwrap_or_else(|error| panic!("{error}"));
    let ((), logged) = logs_at(Level::WARN, || drop(work));
    assert!(
        logged.contains("a unit of work could not roll back"),
        "{logged}"
    );
    let again = scratch.db.begin().unwrap_or_else(|error| panic!("{error}"));
    drop(again);
}
