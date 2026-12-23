/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:31.657077
+ Revised: 	2026/12/20 17:50:21.393600
*/

//! When the cards read their events' TCG+ pages, and what they show when one can't be read.

use super::{
    details::{count, with_page},
    made_up::{World, hobby_port},
    shown::{Log, Shown},
};
use crate::{store_event::MAX_READING, tests::until};
use bounty_board_core::{
    failures::SourceError, log_capture::logs_at, stop::StopSignal, testing::start,
};
use bounty_board_settings::SettingsRepository;
use bounty_board_stores::{
    StoreEvent, StoreEventDetails,
    testing::{in_madrid, store_event, store_event_details},
};
use gpui::TestAppContext;
use jiff::{ToSpan, civil::date};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tracing::Level;

const GONE: &str = "TCG+ no longer has this page: it may have been removed.";

fn stocked(cx: &mut TestAppContext) -> Shown<'_> {
    Shown::new(World::new(&[]).with_pages(), cx)
}

/// The events read so far, whatever order their threads came in.
fn reads(shown: &Shown<'_>) -> Vec<i64> {
    let mut reads = shown.world.reads();
    reads.sort_unstable();
    reads
}

/// Leaves the details of these events open, as a run before did.
fn left_open(world: &World, ids: &[i64]) {
    let saved = world
        .settings
        .update(&mut |all| all.view.stores.open_details = ids.to_vec());
    saved.expect("settings that save");
}

#[gpui::test]
fn test_reopening_soon_after_costs_no_request(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    for _ in 0..3 {
        shown.click("details-1");
    }
    assert_eq!(shown.details(1)["open"], true);
    assert_eq!(reads(&shown), [1, 2], "only the cards' counts");
}

#[gpui::test]
fn test_opening_details_after_the_count_costs_no_request(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-1");
    assert_eq!(count(&shown.details(1)), json!(["12", "/ 16"]));
    assert_eq!(reads(&shown), [1, 2]);
}

#[gpui::test]
fn test_refresh_reads_tcg_plus_again(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-1");
    let full = StoreEventDetails {
        applicants: 16,
        full: true,
        ..store_event_details(1)
    };
    shown.world.pages.known.set(1, Ok(full));
    shown.click("details-1-refresh");
    let asked = "the cards' counts, then the refresh";
    assert_eq!(reads(&shown), [1, 1, 2], "{asked}");
    let details = shown.details(1);
    assert_eq!(count(&details), json!(["16", "/ 16"]));
    let standing = details["summary"]["standing"].to_string();
    assert!(standing.contains("FULL") && !standing.contains("4 places left"));
}

#[gpui::test]
fn test_a_failed_read_says_why_and_retries(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-2"); // Hobby Port: no page
    let problem = format!("Couldn't read the event from TCG+: {GONE}");
    assert_eq!(shown.details(2)["problem"], problem);
    let page = StoreEventDetails {
        applicants: 3,
        ..store_event_details(2)
    };
    shown.world.pages.known.set(2, Ok(page));
    shown.click("details-2-retry");
    let details = shown.details(2);
    assert_eq!(details["problem"], Value::Null);
    assert_eq!(count(&details), json!(["3", "/ 16"]));
}

#[gpui::test]
fn test_a_failed_refresh_keeps_what_was_read(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    shown.click("details-1");
    let down = SourceError::Unreachable("TCG+ down".to_owned());
    shown.world.pages.known.set(1, Err(down));
    shown.click("details-1-refresh");
    let details = shown.details(1);
    assert_eq!(
        details["problem"],
        "Couldn't read the event from TCG+: Couldn't reach TCG+. Check the internet connection and try again in a while."
    );
    assert_eq!(count(&details), json!(["12", "/ 16"]));
}

#[gpui::test]
fn test_while_reading_it_says_so(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    let go = world.pages.hold();
    let mut shown = Shown::at_once(world, cx);
    shown.press("details-1");
    let details = shown.details(1);
    assert!(details["reading"] == true && details["summary"].is_null());
    assert_eq!(details["waiting"], "Reading the event from TCG+…");
    assert!(shown.has("details-1-panel") && !shown.has("details-1-refresh"));
    go.set();
    shown.settle();
    let details = shown.details(1);
    assert_eq!(count(&details), json!(["12", "/ 16"]));
    assert_eq!(details["waiting"], Value::Null);
    let go = shown.world.pages.hold();
    let before = shown.world.reads().len();
    shown.press("details-1-refresh");
    assert_eq!(shown.details(1)["reading"], true);
    shown.press("details-1-refresh"); // it spins and takes no click
    go.set();
    shown.settle();
    assert_eq!(shown.world.reads().len(), before + 1);
}

#[gpui::test]
fn test_details_left_open_are_read_again_on_start(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    left_open(&world, &[1]);
    let mut shown = Shown::new(world, cx);
    assert_eq!(count(&shown.details(1)), json!(["12", "/ 16"]));
    shown.refresh();
    let read = "one read of event 1 for both; event 2 for its count";
    assert_eq!(reads(&shown), [1, 2], "{read}");
}

#[gpui::test]
fn test_a_failed_read_on_start_is_not_retried_by_itself(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    left_open(&world, &[2]);
    let mut shown = Shown::new(world, cx);
    shown.refresh();
    shown.refresh();
    let read = "event 1 only for its card's count; event 2 not again";
    assert_eq!(reads(&shown), [1, 2], "{read}");
}

#[gpui::test]
fn test_window_closed_while_reading_is_logged(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    let go = world.pages.hold();
    let log = Log::default();
    let _listening = log.listen();
    let mut shown = Shown::at_once(world, cx);
    shown.press("details-1");
    let cx = shown.close();
    go.set();
    let dropped = "outcome of details of TCG+ event 1 not shown: its window is closed";
    log.wait_for(dropped, cx);
}

#[gpui::test]
fn test_details_on_a_real_thread(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    let window = std::thread::current().id();
    world.pages.before(move |_| {
        let thread = std::thread::current();
        assert_ne!(thread.id(), window, "the window waits");
        assert_eq!(thread.name(), Some("bounty-board-store-event"));
    });
    let mut shown = Shown::new(world, cx);
    shown.click("details-1");
    assert_eq!(count(&shown.details(1)), json!(["12", "/ 16"]));
}

/// Only a source's own errors were caught: any other ended the thread with the panel saying "Reading…" for good.
#[gpui::test]
fn regression_an_unexpected_error_is_logged_and_shown_instead_of_reading_forever(
    cx: &mut TestAppContext,
) {
    let world = World::new(&[]).with_pages();
    world.pages.before(|id| assert_ne!(id, 1, "status"));
    let (mut shown, log) = logs_at(Level::ERROR, || Shown::new(world, cx));
    shown.click("details-1");
    let details = shown.details(1);
    assert_eq!(
        details["problem"],
        "Couldn't read the event from TCG+: Something went wrong inside the app. The details are in the log."
    );
    assert_eq!(details["reading"], false);
    assert!(log.contains("details of TCG+ event 1 failed"), "{log}");
}

// ------------------------------------------------------------------ a few at a time

/// How many pages are read at once, and the most that ever were.
#[derive(Default)]
struct Crowd {
    now: AtomicUsize,
    most: AtomicUsize,
}

/// `world`'s pages from now on, each held a moment, noting how many are read at once.
fn crowd(world: &World) -> Arc<Crowd> {
    let crowd = Arc::new(Crowd::default());
    let noted = Arc::clone(&crowd);
    world.pages.before(move |_| {
        let now = noted.now.fetch_add(1, Ordering::SeqCst) + 1;
        noted.most.fetch_max(now, Ordering::SeqCst);
        // long enough for any other thread to come in too
        std::thread::sleep(Duration::from_millis(120));
        noted.now.fetch_sub(1, Ordering::SeqCst);
    });
    crowd
}

/// Three times as many events as may be read at once.
fn many() -> Vec<i64> {
    (100..).take(3 * MAX_READING).collect()
}

/// [`many`] events, each at a store of its own.
fn many_listed() -> World {
    let world = World::new(&[]);
    let event = |id: i64| StoreEvent {
        store_id: id,
        store_name: format!("Store {id}"),
        ..store_event(id)
    };
    world.list(many().into_iter().map(event).collect());
    world
}

/// Every open event used to get its own thread at once: many details left open sent that many requests to TCG+
/// together on start.
#[gpui::test]
fn regression_only_a_few_pages_are_read_at_once(cx: &mut TestAppContext) {
    let world = many_listed();
    let crowd = crowd(&world);
    left_open(&world, &many());
    let shown = Shown::new(world, cx);
    assert_eq!(crowd.most.load(Ordering::SeqCst), MAX_READING);
    assert_eq!(reads(&shown), many());
}

/// Every card shown reads its page: many store events must not send that many requests to TCG+ together.
#[gpui::test]
fn regression_only_a_few_card_counts_are_read_at_once(cx: &mut TestAppContext) {
    let world = many_listed();
    let crowd = crowd(&world);
    let shown = Shown::new(world, cx);
    assert_eq!(crowd.most.load(Ordering::SeqCst), MAX_READING);
    assert_eq!(reads(&shown), many());
}

// ------------------------------------------------------------------ players in, on every card

#[gpui::test]
fn test_a_card_whose_page_fails_keeps_its_places_and_says_why_in_the_tooltip(
    cx: &mut TestAppContext,
) {
    let (mut shown, log) = logs_at(Level::WARN, || stocked(cx));
    let badges = shown.details(2)["badges"].clone(); // Hobby Port: no TCG+ page
    let hint = format!("Couldn't read the players in: {GONE}");
    assert_eq!(badges[1], json!(["16 places", "Plain", hint]));
    assert_eq!(shown.told(), [], "no message per card");
    assert!(log.contains("details of TCG+ event 2 failed"), "{log}");
}

#[gpui::test]
fn test_a_full_event_badge_is_red(cx: &mut TestAppContext) {
    let full = StoreEventDetails {
        applicants: 16,
        full: true,
        ..store_event_details(1)
    };
    let mut shown = with_page(full, cx);
    let badge = shown.details(1)["badges"][1].clone();
    let expected = (&json!("16 / 16 players"), &json!("Removed"));
    assert_eq!((&badge[0], &badge[1]), expected);
}

#[gpui::test]
fn test_hidden_capacity_shows_players_only(cx: &mut TestAppContext) {
    for (applicants, text) in [(1, "1 player"), (7, "7 players")] {
        let hidden = StoreEventDetails {
            applicants,
            capacity: None,
            ..store_event_details(1)
        };
        let mut shown = with_page(hidden, cx);
        assert_eq!(shown.details(1)["badges"][1][0], text);
        shown.close();
    }
}

#[gpui::test]
fn test_past_cancelled_and_removed_events_are_not_read(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    let cancelled = StoreEvent {
        cancelled: true,
        ..store_event(3)
    };
    let old = StoreEvent {
        starts_at: in_madrid(date(2026, 10, 3).at(17, 0, 0, 0)),
        ..store_event(4)
    };
    world.list(vec![old, store_event(1), hobby_port(), cancelled]);
    world.change(|views| {
        for at in [0, 2] {
            views[at].removed_at = Some(start());
        }
    });
    let mut shown = Shown::new(world, cx);
    shown.refresh();
    assert_eq!(reads(&shown), [1]);
}

#[gpui::test]
fn test_counts_are_read_again_only_after_15_minutes(cx: &mut TestAppContext) {
    let mut shown = stocked(cx);
    assert_eq!(reads(&shown), [1, 2]);
    shown.world.clock.advance(14.minutes());
    shown.refresh();
    assert_eq!(reads(&shown), [1, 2]);
    shown.world.clock.advance(2.minutes());
    let more = StoreEventDetails {
        applicants: 13,
        ..store_event_details(1)
    };
    shown.world.pages.known.set(1, Ok(more));
    shown.refresh();
    let again = "the failed one is tried again too";
    assert_eq!(reads(&shown), [1, 1, 2, 2], "{again}");
    assert_eq!(shown.details(1)["badges"][1][0], "13 / 16 players");
}

/// The first page to arrive shows on its card while the other is still on its way.
#[gpui::test]
fn unit_each_card_shows_its_count_as_it_arrives(cx: &mut TestAppContext) {
    let world = World::new(&[]).with_pages();
    let (go, held) = (StopSignal::new(), Duration::from_secs(20));
    let hold = go.clone();
    world.pages.before(move |id| {
        if id == 2 {
            hold.wait(held);
        }
    });
    let mut shown = Shown::at_once(world, cx);
    assert_eq!(shown.details(2)["badges"][1][0], "16 places");
    let tab = shown.tab.clone();
    until(shown.cx, "event 1's count", |cx| {
        let first = cx.read(|cx| tab.read(cx).detail(1, cx));
        first["badges"][1][0] == "12 / 16 players"
    });
    assert_eq!(shown.details(2)["reading"], true);
    go.set();
    shown.settle();
}
