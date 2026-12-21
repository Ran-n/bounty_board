/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:35.766207
+ Revised: 	2026/12/21 02:15:35.766207
*/

//! What the Stores tab lists: the filters, the days and a store's page.

use crate::board::StoreEventView;
use crate::store_list::{
    Nothing, StoreList, StoreRow, StoreWords, list_rows, store_events, store_rows, store_summary,
};
use bounty_board_core::option_filter::Toggle;
use bounty_board_core::testing::start;
use bounty_board_i18n::Translator;
use bounty_board_players::Player;
use bounty_board_settings::view_state::StoreFilters;
use bounty_board_settings::{Settings, StoreEventSettings};
use bounty_board_stores::StoreEvent;
use bounty_board_stores::testing::{home, in_madrid, store_event};
use jiff::civil::{DateTime, date};
use jiff::{SignedDuration, tz::TimeZone};
use std::collections::BTreeSet;
use std::sync::LazyLock;

static ENGLISH: LazyLock<Translator> = LazyLock::new(|| {
    let translator = Translator::bundled();
    translator.choose("en");
    translator
});

pub(super) fn words() -> StoreWords<'static> {
    StoreWords::new(&ENGLISH, TimeZone::UTC)
}

fn view(event: StoreEvent) -> StoreEventView {
    StoreEventView {
        event,
        distance_km: Some(1.3),
        favourite: false,
        first_seen: start() - SignedDuration::from_hours(24 * 30),
        removed_at: None,
        last_changed_at: None,
    }
}

fn at(id: i64, store: (i64, &str), wall: DateTime) -> StoreEventView {
    view(StoreEvent {
        store_id: store.0,
        store_name: store.1.to_owned(),
        starts_at: in_madrid(wall),
        ..store_event(id)
    })
}

/// Dragon Cards' tournament on the 10th, Hobby Port's Pirates Party the same day, Meeple's pre-release on the 11th
/// and Dragon Cards' tournament of the day before, over.
pub(super) fn views() -> Vec<StoreEventView> {
    let mut party = at(2, (30, "Hobby Port"), date(2026, 10, 10).at(18, 30, 0, 0));
    party.event.series = "Pirates Party 2026 Vol.3".to_owned();
    party.favourite = true;
    let mut pre = at(3, (31, "Meeple"), date(2026, 10, 11).at(11, 0, 0, 0));
    pre.event.series = "OP-14 Pre-Release Event".to_owned();
    let over = at(4, (7, "Dragon Cards"), date(2026, 10, 3).at(17, 0, 0, 0));
    vec![
        over,
        at(1, (7, "Dragon Cards"), date(2026, 10, 10).at(17, 0, 0, 0)),
        party,
        pre,
    ]
}

fn nobody(_: i64, _: &BTreeSet<i64>) -> bool {
    false
}

fn list(views: &[StoreEventView]) -> StoreList {
    let mut list = StoreList::new(&StoreFilters::default());
    list.offer_types_of(views);
    list
}

fn ids(shown: &[&StoreEventView]) -> Vec<i64> {
    shown.iter().map(|view| view.event.id).collect()
}

#[test]
fn unit_past_events_show_only_when_asked() {
    let views = views();
    let mut list = list(&views);
    assert_eq!(ids(&list.shown(&views, start(), &nobody)), [1, 2, 3]);
    list.show_past = true;
    assert_eq!(ids(&list.shown(&views, start(), &nobody)), [4, 1, 2, 3]);
}

#[test]
fn unit_the_search_matches_store_address_series_and_type_in_any_case() {
    let views = views();
    let mut list = list(&views);
    for (query, expected) in [
        ("  HOBBY ", vec![2]),
        ("pre-release", vec![3]),
        ("store tournament", vec![1]),
        ("vigo", vec![1, 2, 3]),
        ("nowhere", vec![]),
    ] {
        query.clone_into(&mut list.query);
        assert_eq!(
            ids(&list.shown(&views, start(), &nobody)),
            expected,
            "{query}"
        );
    }
}

#[test]
fn unit_favourites_only_keeps_the_favourite_stores() {
    let views = views();
    let mut list = list(&views);
    list.favourites_only = true;
    assert_eq!(ids(&list.shown(&views, start(), &nobody)), [2]);
}

#[test]
fn unit_the_types_are_offered_in_the_menus_order_and_counted_by_the_other_filters() {
    let views = views();
    let mut list = list(&views);
    assert_eq!(
        list.types.options(),
        ["Store Tournament", "Pre-release", "Pirates Party"]
    );
    list.types.toggle(Toggle::of("Pirates Party"));
    assert_eq!(ids(&list.shown(&views, start(), &nobody)), [1, 3]);
    let counts = list.type_counts(&views, start(), &nobody);
    assert_eq!(counts["Pirates Party"], 1);
    list.favourites_only = true;
    let counts = list.type_counts(&views, start(), &nobody);
    assert_eq!(
        [
            counts["Store Tournament"],
            counts["Pre-release"],
            counts["Pirates Party"]
        ],
        [0, 0, 1]
    );
}

fn signed_in(list: &mut StoreList) {
    let player = |id: i64, name: &str| Player {
        id: Some(id),
        username: name.to_owned(),
        ..Player::default()
    };
    let _kept = list
        .registered
        .set_players(&[player(1, "ran"), player(2, "ana")]);
}

/// ran is in event 1, ana in event 3.
fn entered(event_id: i64, players: &BTreeSet<i64>) -> bool {
    (event_id == 1 && players.contains(&1)) || (event_id == 3 && players.contains(&2))
}

#[test]
fn unit_the_registered_filter_keeps_the_events_its_players_are_in() {
    let views = views();
    let mut list = list(&views);
    signed_in(&mut list);
    list.registered.pick("*");
    assert_eq!(ids(&list.shown(&views, start(), &entered)), [1, 3]);
    list.registered.pick("2");
    assert_eq!(ids(&list.shown(&views, start(), &entered)), [3]);
    let counts = list.type_counts(&views, start(), &entered);
    assert_eq!(counts.values().sum::<usize>(), 1);
}

pub(super) fn settings_with_home() -> Settings {
    Settings {
        home: home(),
        ..Settings::default()
    }
}

#[test]
fn unit_nothing_shown_says_what_is_missing_first() {
    let (views, settings) = (views(), settings_with_home());
    let mut list = list(&views);
    let nothing = |list: &StoreList, views: &[StoreEventView], settings: &Settings| {
        list.nothing_shown((views, start()), &entered, (settings, 25))
    };
    let off = Settings {
        stores: StoreEventSettings {
            enabled: false,
            ..StoreEventSettings::default()
        },
        ..settings.clone()
    };
    assert_eq!(nothing(&list, &views, &off), Nothing::Off);
    assert_eq!(
        nothing(&list, &views, &Settings::default()),
        Nothing::NeedsHome
    );
    assert_eq!(nothing(&list, &[], &settings), Nothing::NoneWithin(25));
    assert_eq!(nothing(&list, &views, &settings), Nothing::NoMatch);
    signed_in(&mut list);
    list.registered.pick("1");
    "hobby".clone_into(&mut list.query);
    assert_eq!(nothing(&list, &views, &settings), Nothing::NobodyRegistered);
    "nowhere".clone_into(&mut list.query);
    assert_eq!(nothing(&list, &views, &settings), Nothing::NoMatch);
}

#[test]
fn unit_the_list_is_cut_by_day_and_a_store_page_puts_its_past_last() {
    let views = views();
    let shown: Vec<&StoreEventView> = views.iter().collect();
    let days: Vec<StoreRow<i64>> = list_rows(&shown)
        .into_iter()
        .map(|row| row.map(|view| view.event.id))
        .collect();
    let (third, tenth, eleventh) = (date(2026, 10, 3), date(2026, 10, 10), date(2026, 10, 11));
    use StoreRow::{Card, Day, Header, NoneUpcoming, PastEvents};
    let expected = [
        Day(third),
        Card(4),
        Day(tenth),
        Card(1),
        Card(2),
        Day(eleventh),
        Card(3),
    ];
    assert_eq!(days, expected);
    let own = store_events(&views, 7);
    let page: Vec<StoreRow<i64>> = store_rows(&own, start())
        .into_iter()
        .map(|row| row.map(|view| view.event.id))
        .collect();
    assert_eq!(page, [Header, Day(tenth), Card(1), PastEvents, Card(4)]);
    let over = store_events(&views[..1], 7);
    let page: Vec<StoreRow<i64>> = store_rows(&over, start())
        .into_iter()
        .map(|row| row.map(|view| view.event.id))
        .collect();
    assert_eq!(page, [Header, NoneUpcoming, PastEvents, Card(4)]);
}

#[test]
fn unit_a_store_page_sums_up_its_events() {
    let mut views = views();
    views[0].event.address = "Rúa Nova 2, Vigo".to_owned();
    let own = store_events(&views, 7);
    let summary = store_summary(&own, start()).expect("a store with events");
    assert_eq!(
        summary.addresses,
        ["Rúa Nova 2, Vigo", "Rúa do Príncipe 1, 36202 Vigo"]
    );
    assert_eq!((summary.upcoming, summary.past), (1, 1));
    let facts: Vec<String> = words()
        .store_facts(&summary)
        .into_iter()
        .map(|label| label.text)
        .collect();
    assert_eq!(
        facts,
        [
            "1 upcoming event",
            "1 past event",
            "1.3 km",
            "Store Tournament"
        ]
    );
    assert_eq!(store_summary(&[], start()), None);
    let upcoming = store_events(&views, 31);
    let facts = words().store_facts(&store_summary(&upcoming, start()).expect("events"));
    assert_eq!(facts.len(), 3, "{facts:?}"); // no past events
}

#[test]
fn unit_what_is_saved_keeps_the_details_and_drops_histories_of_events_gone() {
    let mut saved = StoreFilters {
        open_details: vec![1],
        more_details: vec![1],
        radius_km: Some(10),
        history_open: vec![1, 9],
        ..StoreFilters::default()
    };
    let mut list = StoreList::new(&saved);
    assert_eq!(list.history_open, BTreeSet::from([1, 9]));
    list.toggle_history(2);
    list.toggle_history(1);
    "hobby".clone_into(&mut list.query);
    list.open_store = Some(30);
    list.save_into(&mut saved, Some(&BTreeSet::from([1, 2])));
    assert_eq!(saved.history_open, [2]);
    assert_eq!(
        (saved.query.as_str(), saved.open_store),
        ("hobby", Some(30))
    );
    assert_eq!((&saved.open_details, saved.radius_km), (&vec![1], Some(10)));
    list.save_into(&mut saved, None);
    assert_eq!(saved.history_open, [2, 9]);
}

#[test]
fn unit_the_rows_keep_what_they_hold_when_mapped() {
    let rows = [
        StoreRow::Header,
        StoreRow::PastEvents,
        StoreRow::NoneUpcoming,
        StoreRow::Card(1),
    ];
    let mapped: Vec<StoreRow<i64>> = rows.into_iter().map(|row| row.map(|id| id * 2)).collect();
    assert_eq!(
        mapped,
        [
            StoreRow::Header,
            StoreRow::PastEvents,
            StoreRow::NoneUpcoming,
            StoreRow::Card(2)
        ]
    );
}
