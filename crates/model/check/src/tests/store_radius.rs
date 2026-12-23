/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 00:11:07.740422
+ Revised: 	2026/12/21 14:16:46.701029
*/

//! How far the store events are searched and listed: the radius in use, and what the last search covered.

use super::store_events::{at_home, first_sync, listed_ids, placed};
use bounty_board_core::failures::SourceError;
use bounty_board_stores::testing::{FAR, TOWN, store_event};

#[test]
fn test_events_outside_a_smaller_radius_are_neither_shown_nor_removed() {
    let w = at_home();
    first_sync(&w, &[store_event(1), placed(2, 7, TOWN)]);
    w.update(|s| s.stores.radius_km = 10);
    w.store_source.returns(&[store_event(1)]);
    assert!(w.stores.search().unwrap().alerts.is_empty());
    assert_eq!(listed_ids(&w, None), [1]);
}

#[test]
fn test_a_wider_radius_on_the_stores_tab_is_searched_and_listed() {
    let w = at_home();
    w.update(|s| s.view.stores.radius_km = Some(150));
    w.store_source.returns(&[store_event(1), placed(2, 7, FAR)]);
    w.stores.search().unwrap();
    assert_eq!(w.store_source.searched().last().unwrap().radius_km, 150);
    assert_eq!(listed_ids(&w, None), [1, 2]);
    assert_eq!(
        listed_ids(&w, Some(25)),
        [1],
        "what the slider shows while it moves"
    );
}

#[test]
fn test_a_narrower_radius_on_the_stores_tab_lists_less_but_searches_the_whole_area() {
    let w = at_home();
    first_sync(&w, &[store_event(1), placed(2, 7, TOWN)]);
    w.update(|s| s.view.stores.radius_km = Some(10));
    w.store_source
        .returns(&[store_event(1), placed(2, 7, TOWN)]);
    w.stores.search().unwrap();
    assert_eq!(w.store_source.searched().last().unwrap().radius_km, 25);
    assert_eq!(listed_ids(&w, None), [1]);
}

#[test]
fn test_covers_says_whether_the_last_search_reached_a_radius_around_this_home() {
    let w = at_home();
    assert!(!w.stores.covers(10), "nothing searched yet this run");
    w.store_source.returns(&[store_event(1)]);
    w.stores.search().unwrap();
    assert!(w.stores.covers(10) && w.stores.covers(25) && !w.stores.covers(26));
    w.update(|s| s.home.latitude = Some(43.0));
    assert!(
        !w.stores.covers(10),
        "a new home: nothing searched around it yet"
    );
}

#[test]
fn test_a_failed_search_covers_nothing() {
    let w = at_home();
    w.store_source
        .fails(SourceError::Unreachable("TCG+ down".to_owned()));
    w.stores.search().unwrap();
    assert!(!w.stores.covers(1));
}

#[test]
fn regression_a_cut_short_search_does_not_cover_the_radius_it_searched() {
    // The Stores tab was told a widened radius was covered after a search that stopped early, so it never asked
    // again, while the same search was already reported as incomplete.
    let w = at_home();
    w.store_source.returns_cut_short(&[store_event(1)]);
    assert!(
        w.stores
            .search()
            .unwrap()
            .problem_text()
            .contains("too many results")
    );
    assert!(!w.stores.covers(10) && !w.stores.covers(25));
}

#[test]
fn test_a_complete_search_after_a_cut_short_one_covers_the_radius() {
    let w = at_home();
    w.store_source.returns_cut_short(&[store_event(1)]);
    w.stores.search().unwrap();
    w.store_source.returns(&[store_event(1)]);
    w.stores.search().unwrap();
    assert!(w.stores.covers(25));
}

#[test]
fn test_a_cut_short_search_keeps_what_an_earlier_complete_one_covered() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]);
    w.update(|s| s.stores.radius_km = 50);
    w.store_source.returns_cut_short(&[store_event(1)]);
    w.stores.search().unwrap();
    assert!(w.stores.covers(25) && !w.stores.covers(50));
}

#[test]
fn test_a_cut_short_search_is_logged() {
    let w = at_home();
    w.store_source.returns_cut_short(&[store_event(1)]);
    let (_, log) =
        bounty_board_core::log_capture::logs_at(tracing::Level::WARN, || w.stores.search());
    assert!(log.contains("cut short"), "{log}");
}
