/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:58:21.639619
+ Revised: 	2026/12/21 03:23:06.735828
*/

//! What a tournament's card says: its badges in their order and words, the countdown's "soon" cut-off at the days
//! reminders are sent, registration opening or opened, and its date block.

use crate::board::RegionalView;
use crate::recency::RECENT;
use crate::regional_card::{
    Opened, RegionalBadge, Soon, date_block_words, is_faded, regional_badges,
};
use bounty_board_core::dates::DateRange;
use bounty_board_core::testing::{regional, start};
use bounty_board_core::words::Words;
use bounty_board_i18n::Translator;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};
use std::collections::BTreeSet;

const REMIND: i64 = 3;

fn now() -> Timestamp {
    start()
}

fn today() -> Date {
    TimeZone::UTC.to_datetime(now()).date()
}

/// A Regional seen long ago, never changed, undated.
fn seen_long_ago() -> RegionalView {
    RegionalView {
        id: 1,
        regional: regional(),
        span: None,
        first_seen: now() - RECENT - SignedDuration::from_hours(1),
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

/// Starting `days` from today, for two days.
fn in_days(days: i64) -> RegionalView {
    RegionalView {
        span: Some(DateRange {
            start: today() + days.days(),
            end: today() + (days + 1).days(),
        }),
        ..seen_long_ago()
    }
}

fn badges(view: &RegionalView) -> Vec<RegionalBadge> {
    regional_badges(view, (now(), today()), REMIND)
}

fn english() -> Translator {
    let translator = Translator::bundled();
    translator.choose("en");
    translator
}

#[test]
fn unit_an_old_undated_tournament_shows_its_type_alone() {
    assert_eq!(
        badges(&seen_long_ago()),
        [RegionalBadge::Type("Regional".to_owned())]
    );
}

#[test]
fn unit_badges_come_type_removed_new_changed_when_then_registration() {
    let (removed, changed, opens) = (
        now() - SignedDuration::from_hours(5),
        now() - SignedDuration::from_hours(2),
        now() + SignedDuration::from_hours(30),
    );
    let view = RegionalView {
        first_seen: now() - SignedDuration::from_hours(1),
        removed_at: Some(removed),
        last_changed_at: Some(changed),
        registration_opens_at: Some(opens),
        ..in_days(10)
    };
    assert_eq!(
        badges(&view),
        [
            RegionalBadge::Type("Regional".to_owned()),
            RegionalBadge::Removed(removed),
            RegionalBadge::New(view.first_seen),
            RegionalBadge::Changed(changed),
            RegionalBadge::Countdown {
                days: 10,
                soon: Soon::No
            },
            RegionalBadge::Registration(opens, Opened::No),
        ]
    );
}

#[test]
fn unit_a_change_long_ago_shows_no_changed_badge() {
    let view = RegionalView {
        last_changed_at: Some(now() - RECENT - SignedDuration::from_hours(1)),
        ..seen_long_ago()
    };
    assert_eq!(badges(&view).len(), 1);
}

#[test]
fn unit_the_countdown_is_soon_up_to_the_days_reminders_are_sent() {
    let countdown = |days: i64| badges(&in_days(days)).get(1).cloned();
    let soon = |days: i64, soon: Soon| Some(RegionalBadge::Countdown { days, soon });
    assert_eq!(
        countdown(REMIND),
        soon(REMIND, Soon::Yes),
        "the last day of reminders"
    );
    assert_eq!(countdown(REMIND + 1), soon(REMIND + 1, Soon::No));
    assert_eq!(countdown(1), soon(1, Soon::Yes));
}

#[test]
fn unit_on_now_from_its_first_day_to_its_last_and_nothing_once_over() {
    assert_eq!(badges(&in_days(0)).get(1), Some(&RegionalBadge::OnNow));
    assert_eq!(
        badges(&in_days(-1)).get(1),
        Some(&RegionalBadge::OnNow),
        "its last day"
    );
    assert_eq!(
        badges(&in_days(-2)).len(),
        1,
        "over: neither on now nor a countdown"
    );
}

#[test]
fn unit_registration_has_opened_from_the_moment_it_opens() {
    let opening = |opens: Timestamp| {
        let view = RegionalView {
            registration_opens_at: Some(opens),
            ..seen_long_ago()
        };
        badges(&view).pop()
    };
    let at = |opens: Timestamp, opened: Opened| Some(RegionalBadge::Registration(opens, opened));
    assert_eq!(opening(now()), at(now(), Opened::Yes));
    let later = now() + SignedDuration::from_secs(1);
    assert_eq!(opening(later), at(later, Opened::No));
}

#[test]
fn unit_badge_words_and_hints() {
    let translator = english();
    let words = Words::new(&translator, TimeZone::UTC);
    let said = |badge: RegionalBadge| badge.words(&words);
    let stamp = words.local_stamp(now());
    assert_eq!(
        said(RegionalBadge::Type("Treasure Cup".to_owned())),
        (
            "TREASURE CUP".to_owned(),
            Some(translator.t("badge.tournament_type", &[]))
        )
    );
    let hint = |key: &str| Some(translator.t(key, &[("when", &stamp)]));
    assert_eq!(
        said(RegionalBadge::Removed(now())).1,
        hint("badge.gone_from_site")
    );
    assert_eq!(
        said(RegionalBadge::New(now())),
        ("NEW".to_owned(), hint("badge.first_seen"))
    );
    assert_eq!(
        said(RegionalBadge::Changed(now())).1,
        hint("badge.changed_at")
    );
    assert_eq!(said(RegionalBadge::OnNow), ("ON NOW".to_owned(), None));
    let countdown = RegionalBadge::Countdown {
        days: 1,
        soon: Soon::Yes,
    };
    assert_eq!(said(countdown), ("TOMORROW".to_owned(), None));
    let when = words.date(now(), "day_month_time");
    let opens = |opened: Opened, key: &str| {
        let text = translator.t(key, &[("when", &when)]);
        assert_eq!(
            said(RegionalBadge::Registration(now(), opened)),
            (text, None)
        );
    };
    opens(Opened::No, "badge.registration_opens");
    opens(Opened::Yes, "badge.registration_opened");
}

#[test]
fn unit_the_date_block_shows_the_day_over_the_month_and_a_question_mark_undated() {
    let translator = english();
    let view = RegionalView {
        span: Some(DateRange {
            start: jiff::civil::date(2026, 11, 7),
            end: jiff::civil::date(2026, 11, 8),
        }),
        ..seen_long_ago()
    };
    assert_eq!(
        date_block_words(&translator, &view),
        ("7".to_owned(), "NOV".to_owned())
    );
    assert_eq!(
        date_block_words(&translator, &seen_long_ago()),
        ("?".to_owned(), String::new())
    );
}

#[test]
fn unit_a_card_is_faded_once_gone_or_over() {
    assert!(!is_faded(&in_days(-1), today()), "on its last day");
    assert!(is_faded(&in_days(-2), today()), "over");
    let gone = RegionalView {
        removed_at: Some(now()),
        ..in_days(5)
    };
    assert!(is_faded(&gone, today()));
    assert!(!is_faded(&seen_long_ago(), today()), "undated");
}

#[test]
fn unit_a_month_its_language_cant_write_falls_back_to_the_plain_one() {
    let broken = r#"{"date": {"month": "%H", "month_year": "%H"}}"#.to_owned();
    let translator = Translator::from_sources([("en", broken)]);
    let view = RegionalView {
        span: Some(DateRange {
            start: jiff::civil::date(2026, 11, 7),
            end: jiff::civil::date(2026, 11, 7),
        }),
        ..seen_long_ago()
    };
    assert_eq!(
        date_block_words(&translator, &view),
        ("7".to_owned(), "NOV".to_owned())
    );
    let groups = crate::board_filters::group_by_month_in(&translator, &[view]);
    assert_eq!(groups[0].0, "November 2026");
}
