/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:58:21.665668
+ Revised: 	2026/12/21 03:23:06.961583
*/

//! What the Tournaments tab lists by and keeps: nothing while no region is picked, the distance in force only with a
//! home, the filters saved as they were read, only the open cards of tournaments that still exist, and the list's lines
//! a title over each month's cards.

use crate::board::RegionalView;
use crate::board_filters::{MonthRow, month_rows, month_title};
use crate::regional_list::{OpenCards, RegionalList};
use bounty_board_core::dates::DateRange;
use bounty_board_core::events::Regional;
use bounty_board_core::option_filter::Toggle;
use bounty_board_core::testing::{regional, start};
use bounty_board_settings::view_state::{GOING_ANYONE, RegionalFilters};
use jiff::civil::{Date, date};
use std::collections::BTreeSet;

const TODAY: Date = date(2026, 10, 4);

/// Tournament `id` in Europe on `day`, or undated, `km` away.
fn at(id: i64, day: Option<Date>, km: f64) -> RegionalView {
    RegionalView {
        id,
        regional: Regional {
            region: "Europe".to_owned(),
            ..regional()
        },
        span: day.map(|start| DateRange { start, end: start }),
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
        registration_opens_at: None,
        coordinates: None,
        distance_km: Some(km),
        price: None,
        prizes: Vec::new(),
        prize_pictures: Vec::new(),
        tournament: "Regional".to_owned(),
        country: String::new(),
        going: BTreeSet::new(),
    }
}

fn europe() -> Vec<RegionalView> {
    vec![
        at(1, Some(date(2026, 10, 10)), 50.0),
        at(2, Some(date(2026, 10, 20)), 400.0),
        at(3, Some(date(2026, 11, 2)), 50.0),
        at(4, None, 50.0),
    ]
}

/// The filters as saved, Europe offered and followed.
fn listed(saved: &RegionalFilters) -> RegionalList {
    let mut list = RegionalList::new(saved);
    list.regions.offer(vec!["Europe".to_owned()], |_| true);
    list
}

fn ids(views: &[RegionalView]) -> Vec<i64> {
    views.iter().map(|view| view.id).collect()
}

#[test]
fn unit_no_region_picked_shows_no_tournament() {
    let mut list = listed(&RegionalFilters::default());
    assert_eq!(ids(&list.shown(&europe(), None::<()>, TODAY)), [1, 2, 3, 4]);
    list.regions.toggle(Toggle::Option("Europe"));
    assert!(list.shown(&europe(), None::<()>, TODAY).is_empty());
}

#[test]
fn unit_the_distance_limits_only_with_a_home_to_measure_from() {
    let saved = RegionalFilters {
        max_distance_km: 100,
        ..RegionalFilters::default()
    };
    let list = listed(&saved);
    assert_eq!(list.distance, 100, "kept while greyed out");
    assert_eq!(ids(&list.shown(&europe(), None::<()>, TODAY)), [1, 2, 3, 4]);
    assert_eq!(ids(&list.shown(&europe(), Some(()), TODAY)), [1, 3, 4]);
}

#[test]
fn unit_a_distance_not_offered_reads_as_any_distance() {
    let saved = RegionalFilters {
        max_distance_km: 123,
        ..RegionalFilters::default()
    };
    assert_eq!(RegionalList::new(&saved).distance, 0);
}

#[test]
fn unit_the_search_and_the_switches_filter() {
    let mut list = listed(&RegionalFilters::default());
    list.query = "nothing like it".to_owned();
    assert!(list.shown(&europe(), None::<()>, TODAY).is_empty());
    list.query.clear();
    let past = vec![at(5, Some(date(2026, 9, 1)), 1.0)];
    assert!(list.shown(&past, None::<()>, TODAY).is_empty());
    list.show_past = true;
    assert_eq!(ids(&list.shown(&past, None::<()>, TODAY)), [5]);
}

#[test]
fn unit_the_filters_are_saved_as_they_were_read() {
    let saved = RegionalFilters {
        query: "elx".to_owned(),
        regions: Some(vec!["Europe".to_owned()]),
        show_past: true,
        show_removed: true,
        max_distance_km: 250,
        types: Some(vec!["Regional".to_owned()]),
        going: GOING_ANYONE.to_owned(),
        expanded: vec![9],
        prizes_open: vec![8],
        players_open: vec![7],
    };
    let mut again = RegionalFilters {
        expanded: vec![9],
        prizes_open: vec![8],
        players_open: vec![7],
        ..RegionalFilters::default()
    };
    RegionalList::new(&saved).save_into(&mut again);
    assert_eq!(again, saved, "the open cards left as they are");
}

#[test]
fn unit_open_cards_keep_only_tournaments_that_still_exist() {
    let saved = RegionalFilters {
        expanded: vec![1, 2],
        prizes_open: vec![2, 3],
        players_open: vec![3, 1],
        ..RegionalFilters::default()
    };
    let open = OpenCards::new(&saved);
    let mut kept = RegionalFilters::default();
    open.save_into(&mut kept, Some(&[1, 3].into()));
    assert_eq!(
        (kept.expanded, kept.prizes_open, kept.players_open),
        (vec![1], vec![3], vec![1, 3])
    );
    let mut unread = RegionalFilters::default();
    open.save_into(&mut unread, None);
    assert_eq!(
        (unread.expanded, unread.prizes_open, unread.players_open),
        (vec![1, 2], vec![2, 3], vec![1, 3]),
        "all while none were read"
    );
}

#[test]
fn unit_a_title_goes_over_each_months_cards_and_the_undated_ones_last() {
    let shown = europe();
    assert_eq!(
        month_rows(&shown),
        [
            MonthRow::Title(0),
            MonthRow::Card(0),
            MonthRow::Card(1),
            MonthRow::Title(2),
            MonthRow::Card(2),
            MonthRow::Title(3),
            MonthRow::Card(3),
        ]
    );
    let titles: Vec<String> = [0, 2, 3].map(|at| month_title(&shown[at])).into();
    assert_eq!(titles, ["October 2026", "November 2026", "Date TBA"]);
    assert!(month_rows(&[]).is_empty());
}

#[test]
fn unit_the_same_month_of_another_year_gets_a_title_of_its_own() {
    let shown = [
        at(1, Some(date(2026, 10, 10)), 1.0),
        at(2, Some(date(2027, 10, 10)), 1.0),
    ];
    let titles = month_rows(&shown)
        .into_iter()
        .filter(|row| matches!(row, MonthRow::Title(_)))
        .count();
    assert_eq!(titles, 2);
}

#[test]
fn unit_undated_tournaments_alone_still_get_their_title() {
    let shown = [at(4, None, 1.0), at(5, None, 1.0)];
    assert_eq!(
        month_rows(&shown),
        [MonthRow::Title(0), MonthRow::Card(0), MonthRow::Card(1)]
    );
    assert_eq!(month_title(&shown[0]), "Date TBA");
}
