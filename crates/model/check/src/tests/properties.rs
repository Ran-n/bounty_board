/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:08.966537
+ Revised: 	2026/12/21 14:16:46.563048
*/

//! What holds whatever the data: filtering and grouping lose and invent nothing, regions and types come once each,
//! the header shows exactly the problems still there, the diagnostics' settings never carry a masked value, rows of cards
//! hold every card once in its order, and going round pictures always comes back.

use super::world::World;
use crate::board::RegionalView;
use crate::board_filters::{RegionalFilter, filter_regionals, group_by_month, group_by_place};
use crate::card_rows::{CardRow, card_rows};
use crate::diagnostics::masked_settings;
use crate::product_card::{picked_at, turned};
use crate::scheduler::{State, Trouble};
use bounty_board_core::dates::DateRange;
use bounty_board_core::enlarged::Turn;
use bounty_board_core::events::Regional;
use bounty_board_core::geo::Coordinates;
use bounty_board_core::testing::{regional, start};
use bounty_board_settings::Settings;
use jiff::ToSpan;
use jiff::civil::{Date, date};
use proptest::prelude::*;
use std::collections::BTreeSet;

const TODAY: Date = date(2026, 10, 4);

/// A tournament with nothing known but its organizer: no date, place, price or prizes.
fn undated() -> RegionalView {
    RegionalView {
        id: 0,
        regional: regional(),
        span: None,
        first_seen: start(),
        removed_at: None,
        last_changed_at: None,
        registration_opens_at: None,
        coordinates: None,
        distance_km: None,
        price: None,
        prizes: Vec::new(),
        prize_pictures: Vec::new(),
        tournament: String::new(),
        country: String::new(),
        going: BTreeSet::new(),
    }
}

/// A tournament up to 200 days either side of today or undated, in one of a few regions, types and places.
fn view() -> impl Strategy<Value = RegionalView> {
    (
        proptest::option::of(-200_i64..=200),
        proptest::sample::select(vec!["Europe", "Oceania", "Asia", "Atlantis", ""]),
        proptest::sample::select(vec!["Regional", "Treasure Cup", "Zzz"]),
        proptest::option::of((-2_i32..=2, -2_i32..=2)),
        any::<bool>(),
        proptest::collection::btree_set(1_i64..=3, 0..=2),
    )
        .prop_map(|(day, region, kind, place, removed, going)| {
            let coordinates =
                place.map(|(a, b)| Coordinates::new(f64::from(a) / 8.0, f64::from(b) / 8.0));
            RegionalView {
                regional: Regional {
                    region: region.to_owned(),
                    ..regional()
                },
                span: day.map(|d| DateRange {
                    start: TODAY + d.days(),
                    end: TODAY + (d + 1).days(),
                }),
                removed_at: removed.then(start),
                coordinates,
                distance_km: coordinates.map(|c| c.latitude.abs() * 100.0),
                tournament: kind.to_owned(),
                going,
                ..undated()
            }
        })
}

fn views() -> impl Strategy<Value = Vec<RegionalView>> {
    proptest::collection::vec(view(), 0..=8).prop_map(|mut views| {
        for (id, view) in (1..).zip(&mut views) {
            view.id = id;
        }
        views
    })
}

/// Every event shown: nothing filtered out.
fn everything() -> RegionalFilter {
    RegionalFilter {
        show_past: true,
        show_removed: true,
        ..RegionalFilter::default()
    }
}

fn ids(views: &[RegionalView]) -> Vec<i64> {
    views.iter().map(|v| v.id).collect()
}

fn sorted(mut ids: Vec<i64>) -> Vec<i64> {
    ids.sort_unstable();
    ids
}

fn trouble() -> impl Strategy<Value = Trouble> {
    proptest::sample::select(vec![
        Trouble::Iteration,
        Trouble::Check,
        Trouble::Stores,
        Trouble::Products,
    ])
}

proptest! {
    #[test]
    fn property_an_open_filter_keeps_every_tournament_once_in_date_order(views in views()) {
        let kept = filter_regionals(&views, &everything(), TODAY);
        prop_assert_eq!(sorted(ids(&kept)), ids(&views));
        let days: Vec<_> = kept.iter().map(|v| v.span.map_or(Date::MAX, |s| s.start)).collect();
        prop_assert!(days.is_sorted());
    }

    #[test]
    fn property_filtering_twice_is_filtering_once_and_every_limit_holds(
        views in views(),
        region in proptest::sample::select(vec!["Europe", "Asia"]),
        km in proptest::option::of(0_i32..=30),
        going in proptest::option::of(proptest::collection::btree_set(1_i64..=3, 0..=2)),
    ) {
        let filter = RegionalFilter {
            regions: BTreeSet::from([region.to_owned()]),
            max_distance_km: km.map(i64::from),
            going: going.clone(),
            ..RegionalFilter::default()
        };
        let once = filter_regionals(&views, &filter, TODAY);
        prop_assert_eq!(&filter_regionals(&once, &filter, TODAY), &once);
        for v in &once {
            prop_assert!(v.regional.region == region && v.removed_at.is_none() && !v.is_past(TODAY));
            if let Some(km) = km.filter(|km| *km > 0) {
                prop_assert!(v.distance_km.is_some_and(|d| d <= f64::from(km)));
            }
            if let Some(going) = &going {
                prop_assert!(v.going.iter().any(|id| going.contains(id)));
            }
        }
    }

    #[test]
    fn property_month_groups_hold_every_tournament_once_under_one_heading_each(views in views()) {
        let groups = group_by_month(&views);
        let grouped: Vec<i64> = groups.iter().flat_map(|(_, g)| ids(g)).collect();
        prop_assert_eq!(grouped, ids(&filter_regionals(&views, &everything(), TODAY)));
        let labels: BTreeSet<&String> = groups.iter().map(|(label, _)| label).collect();
        prop_assert_eq!(labels.len(), groups.len());
    }

    #[test]
    fn property_pins_hold_every_located_tournament_once_and_one_place_each(views in views()) {
        let pins = group_by_place(&views);
        let pinned: Vec<i64> = pins.iter().flat_map(|g| ids(g)).collect();
        let located: Vec<i64> =
            views.iter().filter(|v| v.coordinates.is_some()).map(|v| v.id).collect();
        prop_assert_eq!(sorted(pinned), located);
        for pin in &pins {
            prop_assert!(ids(pin).is_sorted());
            prop_assert!(pin.iter().all(|v| v.coordinates == pin[0].coordinates));
        }
    }

    #[test]
    fn property_the_settings_to_attach_never_carry_a_masked_value(
        secret in "SECRET[a-zA-Z0-9@.]{1,12}",
        place in (100.0_f64..=150.0, 151.0_f64..=180.0),
    ) {
        let mut settings = Settings::default();
        settings.email.sender.clone_from(&secret);
        settings.email.recipient.clone_from(&secret);
        settings.telegram.chat_id.clone_from(&secret);
        settings.home.label.clone_from(&secret);
        (settings.home.latitude, settings.home.longitude) = (Some(place.0), Some(place.1));
        settings.view.map.center_latitude = Some(place.0);
        settings.view.map.center_longitude = Some(place.1);
        let text = masked_settings(&settings).unwrap().to_string();
        prop_assert!(!text.contains("SECRET"));
        prop_assert!(!text.contains(&place.0.to_string()) && !text.contains(&place.1.to_string()));
    }

    #[test]
    fn property_the_header_shows_exactly_the_problems_still_there(
        steps in proptest::collection::vec(
            (trouble(), proptest::sample::select(vec!["", "One.", "Two."])),
            0..=12,
        ),
    ) {
        let mut state = State::default();
        let mut expected: Vec<(Trouble, &str)> = Vec::new();
        for (source, text) in steps {
            let before = state.last_error();
            let changed = state.set_error(source, super::support::said(text));
            match expected.iter().position(|(s, _)| *s == source) {
                Some(at) if text.is_empty() => { expected.remove(at); }
                Some(at) => expected[at].1 = text,
                None if text.is_empty() => {}
                None => expected.push((source, text)),
            }
            let shown: Vec<&str> = expected.iter().map(|(_, t)| *t).collect();
            prop_assert_eq!(&state.last_error(), &shown.join(" "));
            prop_assert_eq!(changed, before != state.last_error());
        }
    }
}

#[test]
fn unit_regions_and_types_come_known_first_and_once_each() {
    let w = World::new();
    let one = |region: &str, kind: &str| RegionalView {
        regional: Regional {
            region: region.to_owned(),
            ..regional()
        },
        tournament: kind.to_owned(),
        ..undated()
    };
    let views = [
        one("Zealandia", "Zzz"),
        one("Atlantis", "Treasure Cup"),
        one("Europe", "Regional"),
        one("Europe", "Regional"),
        one("", "Aaa"),
    ];
    assert_eq!(w.board.regions(&views), ["Europe", "Atlantis", "Zealandia"]);
    assert_eq!(
        w.board.tournament_types(&views),
        ["Regional", "Treasure Cup", "Aaa", "Zzz"]
    );
}

proptest! {
    /// Each title counts the cards under it, in rows as long as there is room for, the last of a group excepted.
    #[test]
    fn property_rows_of_cards_hold_every_card_once_in_its_order(
        sizes in proptest::collection::vec(0_usize..9, 0..5),
        columns in 1_usize..5,
    ) {
        let groups: Vec<(usize, Vec<(usize, usize)>)> = sizes
            .iter()
            .enumerate()
            .map(|(group, size)| (group, (0..*size).map(|card| (group, card)).collect()))
            .collect();
        let expected: Vec<_> = groups.iter().flat_map(|(_, cards)| cards.clone()).collect();
        let rows = card_rows(groups, columns);
        let mut shown = Vec::new();
        for (at, row) in rows.iter().enumerate() {
            match row {
                CardRow::Title(group, count) => prop_assert_eq!(*count, sizes[*group]),
                CardRow::Cards(cards) => {
                    let goes_on = matches!(rows.get(at + 1), Some(CardRow::Cards(_)));
                    prop_assert!(!cards.is_empty() && cards.len() <= columns);
                    prop_assert!(!goes_on || cards.len() == columns);
                    shown.extend(cards.iter().copied());
                }
            }
        }
        prop_assert_eq!(shown, expected);
    }

    /// One on and one back is where it was, and as many steps as there are pictures go all the way round.
    #[test]
    fn property_going_round_pictures_comes_back(count in 2_usize..8, start in 0_usize..8) {
        let pictures: Vec<String> = (0..count).map(|at| format!("https://img.test/{at}")).collect();
        let first = pictures[start % count].clone();
        let next = turned(&pictures, &first, Turn::Next).expect("another picture");
        prop_assert_ne!(&next, &first);
        prop_assert_eq!(turned(&pictures, &next, Turn::Previous), Some(first.clone()));
        let mut shown = first.clone();
        for _ in 0..count {
            shown = turned(&pictures, &shown, Turn::Next).expect("another picture");
        }
        prop_assert_eq!(picked_at(&pictures, &shown), start % count);
    }
}
