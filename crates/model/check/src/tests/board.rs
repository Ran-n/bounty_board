/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.151495
+ Revised: 	2026/12/20 02:48:21.923247
*/

//! The board and its filters (Python's `tests/application/test_board.py`): views enriched for the window,
//! regions, the calendar, the notification log, filters and grouping, prices and prizes, places, countries, who
//! is going, and the NEW / CHANGED flags every view shares.

use super::support::{at, on, only};
use super::world::World;
use crate::board::{RegionalView, StoreEventView};
use crate::board_filters::{
    RegionalFilter, filter_regionals, group_by_month, group_by_place, undated_label,
};
use crate::products::ProductView;
use crate::recency::{RECENT, Recency};
use bounty_board_alerts::{NewNotification, Notifications};
use bounty_board_core::clock::Clock;
use bounty_board_core::events::Regional;
use bounty_board_core::geo::{Coordinates, Place};
use bounty_board_core::money::{Money, TicketPrice};
use bounty_board_core::store::{UnitOfWork, UnitOfWorkFactory};
use bounty_board_core::testing::{REG_URL, page, regional};
use bounty_board_players::Going;
use bounty_board_products::Prices;
use bounty_board_products::testing::product;
use bounty_board_stores::Venues;
use bounty_board_stores::testing::store_event;
use jiff::{SignedDuration, Timestamp, ToSpan};
use std::collections::{BTreeMap, BTreeSet};

pub fn seed(w: &World, regionals: &[Regional]) {
    w.site.pages(&[page(REG_URL)]);
    w.site.regionals(REG_URL, regionals);
    w.run_check();
}

/// Remembers that looking `venue` up found `place` in `country`.
pub fn locate(w: &World, venue: &str, (latitude, longitude): (f64, f64), country: &str) {
    let place = Place {
        coordinates: Coordinates::new(latitude, longitude),
        country: country.to_owned(),
    };
    let mut work = w.uow.begin().unwrap();
    work.venues()
        .put(venue, Some(&place), w.clock.now())
        .unwrap();
    work.commit().unwrap();
}

fn organizers(views: &[RegionalView]) -> Vec<String> {
    views.iter().map(|v| v.regional.organizer.clone()).collect()
}

#[test]
fn test_views_are_enriched() {
    let w = World::new();
    let note = "Registration begins 2nd November 9AM(CET)";
    seed(
        &w,
        &[Regional {
            registration_note: note.to_owned(),
            ..at("Victory Road", "IFA, Elx, Spain")
        }],
    );
    locate(&w, "IFA, Elx, Spain", (38.26, -0.70), "");
    w.update(|s| {
        s.home.label = "Vigo".to_owned();
        (s.home.latitude, s.home.longitude) = (Some(42.24), Some(-8.72));
    });
    let v = &only(w.board.regionals().unwrap());
    assert!(v.city() == "Elx, Spain" && v.span.unwrap().days() == 2);
    let opens: Timestamp = "2026-11-02T08:00:00Z".parse().unwrap();
    assert_eq!(v.registration_opens_at, Some(opens));
    assert_eq!(v.coordinates, Some(Coordinates::new(38.26, -0.70)));
    assert!((750.0..850.0).contains(&v.distance_km.unwrap()));
    let now = w.clock.now();
    assert!(v.is_new(now) && !v.is_new(now + RECENT + SignedDuration::from_secs(1)));
    assert!(!v.is_changed(now) && v.days_until(w.board.today()) == Some(55));
}

#[test]
fn test_regions_known_first_then_alphabetical() {
    let w = World::new();
    let region = |region: &str, organizer: &str| Regional {
        region: region.to_owned(),
        organizer: organizer.to_owned(),
        ..regional()
    };
    seed(
        &w,
        &[
            region("Oceania", "A"),
            region("Asia", "B"),
            region("Europe", "C"),
        ],
    );
    let views = w.board.regionals().unwrap();
    assert_eq!(w.board.regions(&views), ["Europe", "Oceania", "Asia"]);
}

#[test]
fn test_calendar_skips_undated() {
    let w = World::new();
    seed(&w, &[regional(), on("X", "TBA")]);
    let text = w.board.calendar(&w.board.regionals().unwrap()).unwrap();
    assert_eq!(text.matches("BEGIN:VEVENT").count(), 1);
    assert!(text.contains("UID:regional-1@bounty_board"), "{text}");
}

#[test]
fn test_notifications_unread_and_mark_read() {
    let w = World::new();
    seed(&w, &[regional()]);
    assert_eq!(w.board.unread_count().unwrap(), 1);
    assert_eq!(w.board.mark_all_read().unwrap(), 1);
    assert_eq!(w.board.unread_count().unwrap(), 0);
    assert!(w.board.last_run().unwrap().unwrap().outcome.unwrap().ok);
}

/// Four European tournaments (one past, one undated) and one in Oceania.
fn seed_five(w: &World) {
    let far = Regional {
        region: "Oceania".to_owned(),
        venue: "Sydney, Australia".to_owned(),
        ..on("Far", "October 20, 2026")
    };
    let placed = |organizer: &str, date: &str, venue: &str| Regional {
        venue: venue.to_owned(),
        ..on(organizer, date)
    };
    seed(
        w,
        &[
            placed("Past", "August 15-16, 2026", "Zagreb, Croatia"),
            placed("Soon", "October 10, 2026", "Porto, Portugal"),
            placed("Later", "November 7-8, 2026", "Bordeaux, France"),
            placed("Undated", "TBA", "Somewhere, Spain"),
            far,
        ],
    );
}

#[test]
fn test_filters_and_grouping() {
    let w = World::new();
    seed_five(&w);
    let (views, today) = (w.board.regionals().unwrap(), w.board.today());
    let europe_only = RegionalFilter {
        regions: BTreeSet::from(["Europe".to_owned()]),
        ..RegionalFilter::default()
    };
    let europe = filter_regionals(&views, &europe_only, today);
    assert_eq!(organizers(&europe), ["Soon", "Later", "Undated"]);
    let with_past = RegionalFilter {
        show_past: true,
        ..europe_only
    };
    assert_eq!(
        filter_regionals(&views, &with_past, today)[0]
            .regional
            .organizer,
        "Past"
    );
    let bordeaux = RegionalFilter {
        query: "bordeaux".to_owned(),
        ..RegionalFilter::default()
    };
    assert_eq!(
        organizers(&filter_regionals(&views, &bordeaux, today)),
        ["Later"]
    );
    let near = RegionalFilter {
        max_distance_km: Some(100),
        ..RegionalFilter::default()
    };
    assert!(filter_regionals(&views, &near, today).is_empty());
    let labels: Vec<String> = group_by_month(&europe)
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    assert_eq!(labels, ["October 2026", "November 2026", &undated_label()]);
}

#[test]
fn test_views_carry_price_and_prizes() {
    let w = World::new();
    seed(&w, &[regional()]);
    let view = only(w.board.regionals().unwrap());
    assert!(view.price.is_none() && view.prizes[0].label == "Participation");
    let price = TicketPrice {
        money: Some(Money::new(3800, "EUR")),
        checked_at: w.clock.now(),
    };
    let mut work = w.uow.begin().unwrap();
    work.prices().put(view.id, &price).unwrap();
    work.commit().unwrap();
    let view = only(w.board.regionals().unwrap());
    assert_eq!(view.price.unwrap().money.unwrap().label(), "€38");
}

#[test]
fn test_group_by_place_shares_a_pin_per_venue() {
    let w = World::new();
    seed(
        &w,
        &[
            at("A", "Jaarbeurs, Utrecht, Netherlands"),
            at("B", "Jaarbeurs Hall 2, Utrecht, Netherlands"),
            at("C", "IFA, Elx, Spain"),
            at("D", "Nowhere"),
        ],
    );
    locate(
        &w,
        "Jaarbeurs, Utrecht, Netherlands",
        (52.08801, 5.10501),
        "",
    );
    locate(
        &w,
        "Jaarbeurs Hall 2, Utrecht, Netherlands",
        (52.08799, 5.10499),
        "",
    );
    locate(&w, "IFA, Elx, Spain", (38.26, -0.70), "");
    let groups = group_by_place(&w.board.regionals().unwrap());
    let names: Vec<Vec<String>> = groups.iter().map(|g| organizers(g)).collect();
    assert_eq!(names, [vec!["A", "B"], vec!["C"]]);
}

#[test]
fn test_country_comes_from_geocoding_else_the_address() {
    let w = World::new();
    seed(
        &w,
        &[
            at("Geo", "Hall, Kissimmee, FL 34744"),
            at("Text", "IFA, Elx, Spain"),
            at("Both", "Somewhere, Mexico"),
            at("None", "Official Shop Plano TX"),
        ],
    );
    locate(&w, "Hall, Kissimmee, FL 34744", (28.3, -81.4), "US");
    locate(&w, "Somewhere, Mexico", (1.0, 2.0), "ES"); // geocoding wins
    let countries: BTreeMap<String, String> = w
        .board
        .regionals()
        .unwrap()
        .into_iter()
        .map(|v| (v.regional.organizer, v.country))
        .collect();
    let expected = [("Geo", "US"), ("Text", "ES"), ("Both", "ES"), ("None", "")];
    assert_eq!(
        countries,
        expected.map(|(o, c)| (o.to_owned(), c.to_owned())).into()
    );
}

#[test]
fn test_filter_by_who_is_going() {
    let w = World::new();
    seed(
        &w,
        &[
            on("Ana's", "October 10, 2026"),
            on("Both", "October 11, 2026"),
            on("Nobody's", "October 12, 2026"),
        ],
    );
    let (ana, bo) = (
        w.players.add().unwrap().id.unwrap(),
        w.players.add().unwrap().id.unwrap(),
    );
    let ids: BTreeMap<String, i64> = w
        .board
        .regionals()
        .unwrap()
        .into_iter()
        .map(|v| (v.regional.organizer, v.id))
        .collect();
    w.players.set_going(ids["Ana's"], ana, Going::Yes).unwrap();
    w.players.set_going(ids["Both"], ana, Going::Yes).unwrap();
    w.players.set_going(ids["Both"], bo, Going::Yes).unwrap();
    let (views, today) = (w.board.regionals().unwrap(), w.board.today());
    let shown = |going: Option<&[i64]>| {
        let filter = RegionalFilter {
            going: going.map(|ids| ids.iter().copied().collect()),
            ..RegionalFilter::default()
        };
        organizers(&filter_regionals(&views, &filter, today))
    };
    assert_eq!(shown(None), ["Ana's", "Both", "Nobody's"]);
    assert_eq!(shown(Some(&[ana, bo])), ["Ana's", "Both"]);
    assert_eq!(shown(Some(&[bo])), ["Both"]);
    assert!(
        shown(Some(&[])).is_empty(),
        "no players to go: nothing is someone's"
    );
}

/// Python's `test_going_marks_show_on_the_tournament_and_go_with_the_player` read the marks through the board; its
/// port in `model/players` reads the attendance store, which is all that crate has. This is the board's side.
#[test]
fn unit_going_marks_show_through_the_boards_regionals_and_go_with_the_player() {
    let w = World::new();
    seed(
        &w,
        &[
            regional(),
            Regional {
                organizer: "B".to_owned(),
                ..regional()
            },
        ],
    );
    let going = || -> BTreeMap<i64, BTreeSet<i64>> {
        let views = w.board.regionals().unwrap();
        views.into_iter().map(|v| (v.id, v.going)).collect()
    };
    let ids: Vec<i64> = w.board.regionals().unwrap().iter().map(|v| v.id).collect();
    let [first, second] = ids[..] else {
        panic!("two tournaments: {ids:?}");
    };
    let (ana, bo) = (
        w.players.add().unwrap().id.unwrap(),
        w.players.add().unwrap().id.unwrap(),
    );
    w.players.set_going(first, ana, Going::Yes).unwrap();
    w.players.set_going(first, bo, Going::Yes).unwrap();
    w.players.set_going(second, bo, Going::Yes).unwrap();
    w.players.set_going(second, bo, Going::No).unwrap();
    let marked = BTreeMap::from([
        (first, BTreeSet::from([ana, bo])),
        (second, BTreeSet::new()),
    ]);
    assert_eq!(going(), marked);
    w.players.delete(ana).unwrap();
    assert_eq!(going()[&first], BTreeSet::from([bo]));
}

#[test]
fn test_removed_events_are_hidden_unless_asked_for() {
    let w = World::new();
    seed(&w, &[on("Gone", "November 7-8, 2026")]);
    let view = only(w.board.regionals().unwrap());
    let removed = RegionalView {
        removed_at: Some(w.clock.now()),
        ..view
    };
    let today = w.board.today();
    assert!(
        filter_regionals(
            std::slice::from_ref(&removed),
            &RegionalFilter::default(),
            today
        )
        .is_empty()
    );
    let shown = RegionalFilter {
        show_removed: true,
        ..RegionalFilter::default()
    };
    assert_eq!(
        filter_regionals(std::slice::from_ref(&removed), &shown, today),
        [removed]
    );
}

/// A product first seen and last changed then, not announced.
fn product_view(first_seen: Timestamp, last_changed_at: Option<Timestamp>) -> ProductView {
    ProductView {
        id: 1,
        product: product(),
        first_seen,
        last_changed_at,
        announced: false,
    }
}

#[test]
fn test_every_view_flags_new_and_changed_the_same_way() {
    let w = World::new();
    let now = w.clock.now();
    let (fresh, stale) = (now - RECENT, now - RECENT - SignedDuration::from_secs(1));
    let cases = [
        (fresh, Some(fresh), true, true),
        (stale, Some(stale), false, false),
        (stale, None, false, false),
    ];
    for (first_seen, changed, new, edited) in cases {
        let store_view = StoreEventView {
            event: store_event(101),
            distance_km: None,
            favourite: false,
            first_seen,
            removed_at: None,
            last_changed_at: changed,
        };
        let product_view = ProductView {
            announced: true,
            ..product_view(first_seen, changed)
        };
        assert_eq!(
            (store_view.is_new(now), store_view.is_changed(now)),
            (new, edited)
        );
        assert_eq!(
            (product_view.is_new(now), product_view.is_changed(now)),
            (new, edited)
        );
    }
    assert!(!product_view(fresh, None).is_new(now), "unannounced");
}

#[test]
fn unit_the_latest_200_alerts_are_shown_newest_first() {
    let w = World::new();
    let mut work = w.uow.begin().unwrap();
    for n in 0..=200 {
        let alert = NewNotification {
            kind: "reminder".to_owned(),
            title: format!("alert {n}"),
            body: String::new(),
            link: String::new(),
            regional_id: None,
            page_url: None,
            store_event_id: None,
            product_id: None,
        };
        let at = w.clock.now() + i64::from(n).seconds();
        work.notifications().add(&alert, at).unwrap();
    }
    work.commit().unwrap();
    let shown = w.board.notifications().unwrap();
    assert_eq!(shown.len(), 200);
    assert_eq!(shown[0].title, "alert 200");
    assert_eq!(shown[199].title, "alert 1");
    assert_eq!(w.board.latest_notifications(1).unwrap().len(), 1);
}
