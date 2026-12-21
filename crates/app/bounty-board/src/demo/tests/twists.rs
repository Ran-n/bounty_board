/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 10:27:25.866628
+ Revised: 	2026/12/21 11:02:15.677198
*/

//! The twists the window's own tests need: TCG+'s clock in a world whose clock runs, a world with nothing in it and a
//! window that waits for a quit.

use super::{close, folder, opened};
use crate::demo::{Twist, accounts, late_window, outside::Outside};
use bounty_board_core::{store::Stats, store::UnitOfWorkFactory, testing::start};
use bounty_board_entries::TcgPlusAccountApi;
use jiff::SignedDuration;
use std::sync::Arc;

#[test]
fn unit_tcg_plus_tells_the_time_in_whole_seconds() {
    let (_scratch, folder) = folder();
    let tcg_plus = accounts::tcg_plus(&Arc::new(Outside::of(&folder)));
    assert_eq!(tcg_plus.server_clock(), None, "none until told");
    let now = start() + SignedDuration::from_millis(1500);
    accounts::tell_the_time(&tcg_plus, now);
    let clock = tcg_plus.server_clock().expect("its clock");
    let whole = start() + SignedDuration::from_secs(1);
    assert_eq!((clock.server, clock.received), (whole, now));
}

#[test]
fn unit_an_empty_world_lists_nothing_and_adds_no_player() {
    let (_scratch, folder, services) = opened(&[Twist::Empty]);
    assert_eq!(services.players.all().expect("players"), []);
    assert_eq!(
        services.board.last_run().expect("the log"),
        None,
        "nothing checked yet"
    );
    crate::demo::check(&services).expect("a check of the empty site");
    let run = services
        .board
        .last_run()
        .expect("the log")
        .expect("the check logged");
    assert!(
        run.outcome.as_ref().is_some_and(|outcome| outcome.ok),
        "{run:?}"
    );
    let database = crate::composition::Uow::open(folder.database()).expect("the database");
    let mut work = database.begin().expect("a read");
    let held = work.stats().counts().expect("the counts");
    assert_eq!(
        (held.tournaments, held.store_events, held.products),
        (0, 0, 0)
    );
    drop((work, database));
    close(services);
}

#[test]
fn unit_a_late_window_waits_for_a_quit_asked_for() {
    let (quit, quits) = async_channel::unbounded();
    late_window(&[], &quits); // not this world's twist: at once
    quit.try_send("Quit in the tray menu").expect("asked");
    late_window(&[Twist::LateWindow], &quits);
    assert_eq!(
        quits.try_recv(),
        Ok("Quit in the tray menu"),
        "left for the window"
    );
}
