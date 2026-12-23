/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/21 02:15:35.922906
+ Revised: 	2026/12/21 03:47:27.154577
*/

//! How the Stores tab words what it shows, and its radius slider.

use super::store_list::{settings_with_home, views, words};
use crate::board::StoreEventView;
use crate::store_list::{
    AlertNote, Label, Look, Nothing, RADIUS_STEPS_KM, RadiusSlider, StoreWords, alert_note,
    radius_steps, searches_again,
};
use bounty_board_core::testing::start;
use bounty_board_i18n::Translator;
use bounty_board_settings::{Settings, StoreEventSettings};
use bounty_board_stores::testing::utc;
use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, ToSpan};

const TODAY: Date = date(2026, 10, 4);

#[test]
fn test_days_are_named_today_and_tomorrow_then_by_weekday() {
    let words = words();
    assert_eq!(words.day_title(TODAY, TODAY), "Today · Sun 04 Oct");
    let tomorrow = TODAY.checked_add(1.day()).expect("a day");
    assert_eq!(words.day_title(tomorrow, TODAY), "Tomorrow · Mon 05 Oct");
    let after = TODAY.checked_add(2.days()).expect("a day");
    assert_eq!(words.day_title(after, TODAY), "Tuesday 06 October");
}

#[test]
fn unit_the_alert_note_says_why_a_store_alerts_or_not() {
    let views = views();
    let (dragon, hobby) = (&views[1], &views[2]);
    let mut stores = StoreEventSettings::default();
    assert_eq!(alert_note(&stores, dragon), AlertNote::Near(10));
    assert_eq!(alert_note(&stores, hobby), AlertNote::Favourite);
    let far = StoreEventView {
        distance_km: Some(22.0),
        ..dragon.clone()
    };
    assert_eq!(alert_note(&stores, &far), AlertNote::Far(10));
    stores.alert_radius_km = 0;
    assert_eq!(alert_note(&stores, &far), AlertNote::FavouritesOnly);
    stores.alert_kinds = vec!["Pre-release".to_owned()];
    let off = alert_note(&stores, dragon);
    assert_eq!(off, AlertNote::KindOff("Store Tournament".to_owned()));
    let words = words();
    let said = [
        off,
        AlertNote::Favourite,
        AlertNote::Near(10),
        AlertNote::FavouritesOnly,
        AlertNote::Far(10),
    ]
    .map(|note| words.alert_note(&note));
    assert!(said[0].starts_with("Store Tournament events don't alert you"));
    assert!(said[1].contains("always alert you"));
    assert!(said[2].contains("within your alert distance (10 km)"));
    assert!(said[3].contains("only favourite stores do"));
    assert!(said[4].contains("farther than your alert distance (10 km)"));
}

#[test]
fn unit_why_nothing_is_listed_in_words() {
    let words = words();
    let said = [
        Nothing::Off,
        Nothing::NeedsHome,
        Nothing::NoneWithin(75),
        Nothing::NobodyRegistered,
        Nothing::NoMatch,
    ]
    .map(|nothing| words.nothing(nothing));
    assert!(said[0].contains("turned off"));
    assert!(said[1].contains("Set your home location"));
    assert!(said[2].contains("No store events within 75 km"));
    assert_eq!(said[3], "No events with these players registered.");
    assert_eq!(said[4], "No store events match these filters.");
    assert_eq!(words.count(2, 3), "2 of 3 store events");
    assert_eq!(words.count(0, 1), "0 of 1 store event");
}

fn texts(labels: &[Label]) -> Vec<(&str, Look)> {
    labels
        .iter()
        .map(|label| (label.text.as_str(), label.look))
        .collect()
}

#[test]
fn unit_a_cards_badges_say_what_is_new_soon_and_opening() {
    let words = words();
    let mut dragon = views()[1].clone();
    dragon.first_seen = start();
    dragon.last_changed_at = Some(start());
    dragon.event.registration_opens_at = Some(utc(date(2026, 10, 5).at(17, 0, 0, 0)));
    let lead = words.lead_badges(&dragon, (start(), TODAY), 1);
    let expected = [
        ("NEW", Look::New),
        ("CHANGED", Look::Changed),
        ("in 6d", Look::Plain),
        ("Registration opens 05 Oct 17:00", Look::Info),
        ("Store Tournament", Look::Plain),
    ];
    assert_eq!(texts(&lead), expected);
    assert_eq!(
        lead[0].hint.as_deref(),
        Some("First seen 04 Oct 2026 10:00")
    );
    let soon = words.lead_badges(&dragon, (start(), date(2026, 10, 9)), 1);
    assert!(soon.contains(&Label {
        text: "TOMORROW".to_owned(),
        look: Look::Soon,
        hint: None
    }));
    let later = start() + SignedDuration::from_hours(24 * 2);
    let opened = words.lead_badges(&dragon, (later, TODAY), 1);
    assert!(
        opened
            .iter()
            .any(|label| label.text == "Registration opened 05 Oct 17:00")
    );
}

#[test]
fn unit_a_gone_or_cancelled_card_says_so_and_a_past_one_has_no_countdown() {
    let words = words();
    let mut gone = views()[0].clone();
    gone.removed_at = Some(start());
    gone.event.cancelled = true;
    gone.event.registration_opens_at = Some(start());
    let lead = words.lead_badges(&gone, (start(), TODAY), 1);
    let expected = [
        ("REMOVED", Look::Removed),
        ("CANCELLED", Look::Removed),
        ("Store Tournament", Look::Plain),
    ];
    assert_eq!(texts(&lead), expected);
    assert_eq!(
        lead[0].hint.as_deref(),
        Some("Gone from TCG+ since 04 Oct 2026 10:00")
    );
    assert_eq!(lead[2].hint.as_deref(), Some("Event type"));
    let near = words.distance_badge(Some(1.3)).expect("a distance");
    assert_eq!(
        (near.text.as_str(), near.hint.as_deref()),
        ("1.3 km", Some("Distance from home"))
    );
    assert_eq!(words.distance_badge(None), None);
}

#[test]
fn unit_a_card_says_when_its_event_starts_in_the_stores_own_time() {
    let words = words();
    let dragon = &views()[1].event;
    assert_eq!(words.starts(dragon), "Saturday 17:00");
    assert_eq!(words.month(dragon), "OCT");
    assert_eq!(words.kind("Other"), "Other");
}

#[test]
fn unit_the_slider_stops_at_the_steps_and_the_radii_in_settings() {
    assert_eq!(radius_steps(&[]), RADIUS_STEPS_KM);
    let steps = radius_steps(&[42, 25, 42]);
    assert_eq!(steps.len(), RADIUS_STEPS_KM.len() + 1);
    assert!(steps.is_sorted() && steps.contains(&42));
    let mut settings = Settings::default();
    settings.stores.radius_km = 42;
    let slider = RadiusSlider::new(&settings);
    assert_eq!((slider.km(), slider.steps()[slider.at()]), (42, 42));
    assert!(slider.is_on_settings(&settings));
    assert_eq!(slider.pick(&settings), None);
}

#[test]
fn unit_a_pick_is_saved_unless_it_is_the_radius_in_settings() {
    let mut settings = Settings::default();
    settings.view.stores.radius_km = Some(10);
    let mut slider = RadiusSlider::new(&settings);
    assert_eq!(slider.km(), 10);
    assert!(!slider.is_on_settings(&settings));
    assert_eq!(slider.pick(&settings), Some(10));
    let at = slider
        .steps()
        .iter()
        .position(|km| *km == 25)
        .expect("25 km");
    slider.move_to(at);
    assert_eq!(slider.pick(&settings), None);
    slider.move_to(usize::MAX);
    assert_eq!(slider.km(), 500);
    let words = words();
    assert_eq!(words.radius(10), "Within 10 km");
    assert_eq!(
        words.radius_reset(25),
        "Back to 25 km, the radius in Settings"
    );
}

#[test]
fn unit_tcg_plus_is_searched_again_only_past_the_area_searched() {
    let mut settings = settings_with_home();
    settings.view.stores.radius_km = Some(150);
    assert!(searches_again(&settings, |km| km < 150));
    assert!(!searches_again(&settings, |km| km <= 150));
    assert!(!searches_again(&Settings::default(), |_| false));
    settings.stores.enabled = false;
    assert!(!searches_again(&settings, |_| false));
}

#[test]
fn unit_a_day_its_language_cant_write_falls_back_to_the_plain_date_and_is_logged() {
    let broken = r#"{"date": {"weekday_long": "%H", "weekday_day_month": "%H"},
        "stores": {"today": "Today", "day_named": "{name} · {day}"}}"#;
    let translator = Translator::from_sources([("en", broken.to_owned())]);
    let words = StoreWords::new(&translator, TimeZone::UTC);
    let after = TODAY.checked_add(2.days()).expect("a day");
    let (titles, log) = bounty_board_core::log_capture::logs(|| {
        (words.day_title(after, TODAY), words.day_title(TODAY, TODAY))
    });
    assert_eq!(
        titles,
        ("2026-10-06".to_owned(), "Today · 2026-10-04".to_owned())
    );
    assert_eq!(log.matches("a date can't be shown in").count(), 2, "{log}");
    assert!(
        log.contains("weekday_long") && log.contains("weekday_day_month"),
        "{log}"
    );
    assert!(log.contains("bounty_board::store_list"), "{log}");
}
