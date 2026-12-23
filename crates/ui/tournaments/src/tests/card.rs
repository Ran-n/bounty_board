/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:10.030877
+ Revised: 	2026/12/21 02:15:10.030877
*/

//! One tournament card: its badges (removed, new, changed, on now, countdown, registration opening, distance), and its
//! buttons (Register greyed out once gone, Add to calendar without dates, History only after a change). The ported
//! cases of `tests/ui/test_regional_card.py` that need no click; `rendered` clicks the others.

use super::made_up::World;
use super::opened::{card, read, tab};
use bounty_board_check::{RECENT, RegionalView};
use bounty_board_core::{
    dates::DateRange,
    events::FieldChange,
    testing::{regional, start},
};
use bounty_board_settings::SettingsRepository;
use gpui::TestAppContext;
use jiff::{SignedDuration, Timestamp, ToSpan, civil::Date};
use serde_json::Value;
use std::collections::BTreeSet;

fn today() -> Date {
    bounty_board_core::clock::local_date(start())
}

/// Long enough ago to be neither new nor changed.
fn old() -> Timestamp {
    start() - RECENT - SignedDuration::from_hours(24)
}

/// The tournament of the ported tests: ten days away, seen long ago.
fn view() -> RegionalView {
    let first = today().checked_add(10.days()).expect("a day");
    let last = today().checked_add(11.days()).expect("a day");
    RegionalView {
        id: 7,
        regional: regional(),
        span: Some(DateRange {
            start: first,
            end: last,
        }),
        first_seen: old(),
        removed_at: None,
        last_changed_at: None,
        registration_opens_at: None,
        coordinates: None,
        distance_km: None,
        price: None,
        prizes: Vec::new(),
        prize_pictures: Vec::new(),
        tournament: "Regional".to_owned(),
        country: String::new(),
        going: BTreeSet::new(),
    }
}

/// `view`'s card, past and removed ones listed too.
fn shown(view: RegionalView, cx: &mut TestAppContext) -> Value {
    let world = World::new(vec![view]);
    let listed = |settings: &mut bounty_board_settings::Settings| {
        settings.view.regionals.show_past = true;
        settings.view.regionals.show_removed = true;
    };
    world.settings.update(&mut { listed }).expect("saved");
    let (tab, _, cx) = tab(&world, cx);
    card(&tab, 7, cx)
}

fn badges(card: &Value) -> Vec<String> {
    serde_json::from_value(card["badges"].clone()).expect("the badges")
}

fn days_away(starts: i64, ends: i64) -> Option<DateRange> {
    let day = |days: i64| today().checked_add(days.days()).expect("a day");
    Some(DateRange {
        start: day(starts),
        end: day(ends),
    })
}

#[gpui::test]
fn test_a_plain_upcoming_tournament(cx: &mut TestAppContext) {
    let card = shown(view(), cx);
    let shown = badges(&card);
    assert!(
        shown.contains(&"REGIONAL".to_owned()) && shown.contains(&"in 10d".to_owned()),
        "{shown:?}"
    );
    assert!(
        !shown
            .iter()
            .any(|badge| ["NEW", "CHANGED", "REMOVED", "ON NOW"].contains(&badge.as_str()))
    );
    assert_eq!(card["history"], Value::Null, "no History button");
}

#[gpui::test]
fn test_new_changed_and_removed_badges(cx: &mut TestAppContext) {
    let gone = RegionalView {
        first_seen: start() - SignedDuration::from_hours(1),
        last_changed_at: Some(start()),
        removed_at: Some(start()),
        ..view()
    };
    let card = shown(gone, cx);
    let shown = badges(&card);
    assert!(
        ["NEW", "CHANGED", "REMOVED"]
            .iter()
            .all(|badge| shown.contains(&(*badge).to_owned())),
        "{shown:?}"
    );
    assert_eq!(card["register"], false);
    assert_eq!(card["faded"], true, "faded once gone");
}

#[gpui::test]
fn test_on_now_instead_of_a_countdown(cx: &mut TestAppContext) {
    let card = shown(
        RegionalView {
            span: days_away(-1, 1),
            ..view()
        },
        cx,
    );
    let shown = badges(&card);
    assert!(
        shown.contains(&"ON NOW".to_owned()) && !shown.iter().any(|badge| badge.starts_with("in "))
    );
}

/// The first day was left out: a two-day tournament said TODAY on day one and ON NOW only on day two.
#[gpui::test]
fn regression_a_tournament_is_on_now_from_its_first_day_to_its_last(cx: &mut TestAppContext) {
    for (starts, ends, on_now) in [
        (0, 1, true),
        (0, 0, true),
        (-1, 0, true),
        (1, 2, false),
        (-2, -1, false),
    ] {
        let card = shown(
            RegionalView {
                span: days_away(starts, ends),
                ..view()
            },
            cx,
        );
        assert_eq!(
            badges(&card).contains(&"ON NOW".to_owned()),
            on_now,
            "{starts}..{ends}"
        );
    }
}

#[gpui::test]
fn test_registration_opening_says_opens_or_opened(cx: &mut TestAppContext) {
    let soon = shown(
        RegionalView {
            registration_opens_at: Some(start() + 24.hours()),
            ..view()
        },
        cx,
    );
    assert!(
        badges(&soon)
            .iter()
            .any(|badge| badge.starts_with("Registration opens ")),
        "{soon}"
    );
    let past = shown(
        RegionalView {
            registration_opens_at: Some(start() - 24.hours()),
            ..view()
        },
        cx,
    );
    assert!(
        badges(&past)
            .iter()
            .any(|badge| badge.starts_with("Registration opened ")),
        "{past}"
    );
}

#[gpui::test]
fn test_distance_badge(cx: &mut TestAppContext) {
    let card = shown(
        RegionalView {
            distance_km: Some(120.4),
            ..view()
        },
        cx,
    );
    assert!(badges(&card).contains(&"120 km".to_owned()), "{card}");
}

#[gpui::test]
fn test_undated_tournament_cannot_go_in_the_calendar(cx: &mut TestAppContext) {
    let card = shown(
        RegionalView {
            span: None,
            ..view()
        },
        cx,
    );
    assert_eq!(card["calendar"], false);
    assert_eq!(card["day"][0], "?");
}

#[gpui::test]
fn test_history_button_and_panel(cx: &mut TestAppContext) {
    let world = World::new(vec![RegionalView {
        last_changed_at: Some(old()),
        ..view()
    }]);
    let change = FieldChange {
        field: "venue".to_owned(),
        old: "A".to_owned(),
        new: "B".to_owned(),
    };
    world.data.changed(7, vec![(old(), change)]);
    let (tab, _, cx) = tab(&world, cx);
    assert_eq!(card(&tab, 7, cx)["history"], "History");
    tab.update(cx, |tab, cx| tab.toggle_history(7, cx));
    read(&tab, cx);
    let opened = card(&tab, 7, cx);
    assert_eq!(
        (&opened["history"], &opened["history_lines"]),
        (&"Hide history".into(), &1.into())
    );
    assert_eq!(world.settings.current().view.regionals.expanded, [7]);
}
