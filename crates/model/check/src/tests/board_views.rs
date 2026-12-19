/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.247882
+ Revised: 	2026/12/19 23:21:45.711301
*/

//! What the board's views answer about their dates, the board's own reads, and the store events' history beyond
//! what Python's `tests/application/test_board.py` asks.

use super::board::{locate, seed};
use super::store_events::{at_home, event, first_sync};
use super::support::{at, dated, kind_of, only};
use super::world::World;
use crate::board_filters::group_by_place;
use crate::products::ProductView;
use crate::recency::Recency;
use bounty_board_core::clock::Clock;
use bounty_board_core::events::Regional;
use bounty_board_core::money::Money;
use bounty_board_core::testing::REG_URL;
use bounty_board_products::testing::product;
use bounty_board_stores::testing::store_event;
use jiff::ToSpan;
use jiff::civil::date;

#[test]
fn unit_a_tournament_is_on_from_its_first_day_to_its_last() {
    let w = World::new();
    seed(&w, &[dated("October 10-11, 2026")]);
    let view = only(w.board.regionals().unwrap());
    for (day, ongoing, past) in [(9, false, false), (10, true, false), (11, true, false)] {
        let today = date(2026, 10, day);
        assert_eq!(
            (view.is_ongoing(today), view.is_past(today)),
            (ongoing, past),
            "{today}"
        );
    }
    let after = date(2026, 10, 12);
    assert!(!view.is_ongoing(after) && view.is_past(after));
    assert_eq!(view.days_until(date(2026, 10, 8)), Some(2));
}

#[test]
fn unit_an_undated_tournament_is_neither_on_nor_past() {
    let w = World::new();
    seed(&w, &[dated("TBA")]);
    let view = only(w.board.regionals().unwrap());
    let today = w.board.today();
    assert!(!view.is_ongoing(today) && !view.is_past(today));
    assert_eq!(view.days_until(today), None);
}

#[test]
fn unit_a_store_event_counts_days_in_its_own_zone_and_is_past_once_started() {
    let w = at_home();
    first_sync(&w, &[store_event(1)]); // 2026-10-10 17:00 in Madrid
    let view = only(w.board.store_events(None).unwrap());
    assert_eq!(view.days_until(w.board.today()), 6);
    let starts = view.event.starts_at.timestamp();
    assert!(!view.is_past(w.board.now()) && !view.is_past(starts));
    assert!(view.is_past(starts + 1.second()));
}

#[test]
fn unit_the_board_reads_pages_and_a_store_events_changes() {
    let w = at_home();
    seed(&w, &[]);
    let pages = w.board.pages().unwrap();
    assert!(pages.len() == 1 && pages[0].page.url == REG_URL);
    first_sync(&w, &[store_event(1)]);
    assert!(w.board.store_event_changes(1).unwrap().is_empty());
    w.clock.advance(1.hour());
    w.store_source
        .returns(&[event(1, |e| e.entry_fee = Some(Money::new(800, "EUR")))]);
    w.stores.search().unwrap();
    let changes = w.board.store_event_changes(1).unwrap();
    assert_eq!(changes.len(), 1);
    let (when, change) = &changes[0];
    assert!(*when == w.clock.now() && change.field == "entry_fee");
    assert_eq!((change.old.as_str(), change.new.as_str()), ("€5", "€8"));
}

#[test]
fn unit_a_tournaments_changes_and_its_pages_come_newest_first() {
    let w = World::new();
    seed(&w, &[dated("October 10-11, 2026")]);
    let id = w.board.regionals().unwrap()[0].id;
    w.clock.advance(1.hour());
    w.site
        .pages(&[kind_of(REG_URL, "Regionals B", "Tournament")]); // the page's title
    w.run_check();
    w.clock.advance(1.hour());
    w.site.regionals(REG_URL, &[dated("October 12-13, 2026")]); // the tournament's own date
    w.run_check();
    let changes = w.board.changes(id).unwrap();
    let fields: Vec<&str> = changes.iter().map(|(_, c)| c.field.as_str()).collect();
    assert_eq!(fields, ["date_text", "title"]);
    assert!(
        w.board.changes(id + 1).unwrap().is_empty(),
        "an unknown tournament has none"
    );
}

#[test]
fn unit_every_view_says_when_it_was_first_seen() {
    let w = at_home();
    let now = w.clock.now();
    seed(&w, &[dated("October 10-11, 2026")]);
    first_sync(&w, &[store_event(1)]);
    w.product_source.returns(&[product()]);
    w.products.read().unwrap();
    let product_view: ProductView = only(w.products.listing().unwrap());
    let views: [&dyn Recency; 3] = [
        &only(w.board.regionals().unwrap()),
        &only(w.board.store_events(None).unwrap()),
        &product_view,
    ];
    for view in views {
        assert!(view.first_seen() == now && view.last_changed_at().is_none());
    }
    assert_eq!(w.products.last_read().unwrap(), Some(now));
}

#[test]
fn unit_places_either_side_of_zero_share_a_pin() {
    let w = World::new();
    let hall = |organizer: &str, venue: &str| Regional {
        link: format!("https://reg.test/{organizer}"),
        ..at(organizer, venue)
    };
    seed(&w, &[hall("A", "East Hall"), hall("B", "West Hall")]);
    locate(&w, "East Hall", (51.4780, 0.00001), "");
    locate(&w, "West Hall", (51.4780, -0.00001), "");
    assert_eq!(group_by_place(&w.board.regionals().unwrap()).len(), 1);
}
