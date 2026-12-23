/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 10:27:25.866628
+ Revised: 	2026/12/23 07:47:16.442293
*/

//! The twists the window's own tests need: TCG+'s clock in a world whose clock runs, a world with nothing in it, a
//! window that waits for a quit and an update whose download waits.

use super::{close, folder, opened};
use crate::demo::{Twist, accounts, late_window, outside::Outside, pc, web::NEW_VERSION};
use bounty_board_core::{
    StopSignal,
    store::Stats,
    store::UnitOfWorkFactory,
    testing::{FakeClock, start},
};
use bounty_board_entries::TcgPlusAccountApi;
use bounty_board_update::{Watch, testing::release};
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

/// A warm-up at the start, before the clock's thread first ticked, found no clock and warned (twice, on a busy PC and
/// on a runner): TCG+ knows the time as soon as the clock runs.
#[test]
fn regression_tcg_plus_knows_the_time_as_soon_as_the_clock_runs() {
    let (_scratch, folder) = folder();
    let tcg_plus = accounts::tcg_plus(&Arc::new(Outside::of(&folder)));
    crate::demo::running(&FakeClock::new(start()), &tcg_plus);
    let clock = tcg_plus.server_clock().expect("its clock at once");
    assert!(clock.server >= start(), "{clock:?}");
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

#[test]
fn regression_the_held_download_is_rechecked_as_the_app_s_own_downloader_checks_it() {
    // Without forwarding the recheck, the demo's downloader refused every prepared build, so its Restart to update
    // deleted the build it had just prepared.
    let (_scratch, folder) = folder();
    let system = pc::system(
        &Arc::new(Outside::of(&folder)),
        &folder,
        &[Twist::NewVersion],
    );
    std::fs::write(folder.root().join(pc::FINISH_DOWNLOAD), "").expect("the download goes on");
    let watch = Watch {
        progress: &mut |_, _| {},
        stop: &StopSignal::new(),
    };
    let target = folder.root().join("updates").join(NEW_VERSION);
    let program = system
        .downloader
        .download(&release(NEW_VERSION), &target, watch)
        .expect("downloaded and proven");
    system
        .downloader
        .recheck(NEW_VERSION, &program)
        .expect("the prepared build passes its recheck");
    std::fs::write(&program, b"MZ changed since").expect("the build changed");
    assert!(
        system.downloader.recheck(NEW_VERSION, &program).is_err(),
        "a changed build is refused"
    );
}

/// The README's Map picture is the only run that draws the real tiles, and it never fetches them from this PC.
#[test]
fn unit_the_real_tiles_go_only_through_a_proxy() {
    use crate::demo::real_tiles::{RealTilesError, proxy, real_tiles};
    let (_scratch, folder) = folder();
    let none = |_: &str| None;
    assert_eq!(proxy(none), Err(RealTilesError::NoProxy));
    assert_eq!(
        proxy(|_: &str| Some(" ".to_owned())),
        Err(RealTilesError::NoProxy)
    );
    assert!(real_tiles(&folder, none).is_err_and(|error| error == RealTilesError::NoProxy));
    let tor = |name: &str| (name == "https_proxy").then(|| "socks5h://127.0.0.1:9050".to_owned());
    assert_eq!(proxy(tor).as_deref(), Ok("socks5h://127.0.0.1:9050"));
    let tiles = real_tiles(&folder, tor).expect("the real tiles");
    let key = bounty_board_map::TileKey::new(
        bounty_board_map::TileLayer::Base(bounty_board_map::Shade::Light),
        3,
        4,
        2,
    );
    assert!(tiles.url(key).starts_with("https://"), "{}", tiles.url(key));
    assert!(
        tiles
            .path_for(key)
            .starts_with(folder.root().join("map_tiles"))
    );
    let broken = |_: &str| Some("not a proxy".to_owned());
    assert!(matches!(
        real_tiles(&folder, broken),
        Err(RealTilesError::Proxy(_))
    ));
}

#[test]
fn unit_the_real_tiles_twist_is_asked_for_by_name() {
    assert_eq!(Twist::parse("real-tiles"), Ok(vec![Twist::RealTiles]));
}
