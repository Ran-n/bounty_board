/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:05.902762
+ Revised: 	2026/12/15 16:19:28.466540
*/

//! `tests/domain/test_store_events.py`: identity by TCG+ ID, change detection in display form, which events may be
//! reported removed, the store event types and the store settings. Its alert cases are ported by A4 with
//! `model/alerts`.

use crate::changes::{diff_store_events, store_event_changes, store_event_changes_in};
use crate::fields::{STORE_EVENT_FIELDS, fee_text, stored_fields, stored_fields_in};
use crate::store_events::{StoreEvent, StoredStoreEvent};
use crate::testing::{in_madrid, store_event, utc};
use bounty_board_core::events::FieldChange;
use bounty_board_core::money::Money;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use std::collections::BTreeMap;

fn always(_: &StoreEvent) -> bool {
    true
}

fn stored(events: &[(StoreEvent, bool)]) -> BTreeMap<i64, StoredStoreEvent> {
    events
        .iter()
        .map(|(event, removed)| {
            let stored = StoredStoreEvent {
                event: event.clone(),
                removed: *removed,
            };
            (event.id, stored)
        })
        .collect()
}

#[test]
fn test_link_points_at_the_tcg_plus_event_page() {
    assert_eq!(
        store_event(7566069).link(),
        "https://www.bandai-tcg-plus.com/event/7566069"
    );
}

#[test]
fn test_fee_text() {
    let cases = [
        (None, ""),
        (Some(Money::new(0, "EUR")), "Free"),
        (Some(Money::new(700, "EUR")), "€7"),
        (Some(Money::new(550, "GBP")), "£5.50"),
    ];
    for (fee, shown) in cases {
        assert_eq!(fee_text(fee.as_ref()), shown, "{fee:?}");
    }
}

#[test]
fn test_diff_adds_matches_and_removes_by_id() {
    let (kept, gone) = (store_event(1), store_event(2));
    let stored = stored(&[(kept.clone(), false), (gone, false)]);
    let diff = diff_store_events(&stored, &[kept, store_event(3)], always);
    assert_eq!(diff.added.iter().map(|e| e.id).collect::<Vec<_>>(), [3]);
    assert_eq!(diff.matched.iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
    assert!(diff.changed().is_empty());
    assert_eq!(diff.removed, [2]);
}

#[test]
fn test_diff_only_removes_what_should_still_be_listed() {
    let started = StoreEvent {
        starts_at: in_madrid(DateTime::constant(2026, 9, 1, 10, 0, 0, 0)),
        ..store_event(1)
    };
    let cutoff = in_madrid(DateTime::constant(2026, 10, 1, 0, 0, 0, 0));
    let diff = diff_store_events(&stored(&[(started, false)]), &[], |e| e.starts_at > cutoff);
    assert!(diff.removed.is_empty());
}

#[test]
fn test_diff_does_not_remove_twice_and_reports_restored() {
    let e = store_event(1);
    let gone = stored(&[(e.clone(), true)]);
    assert!(diff_store_events(&gone, &[], always).removed.is_empty());
    let back = diff_store_events(&gone, &[e], always);
    assert!(!back.restored().is_empty());
    assert_eq!(back.restored()[0].key, 1);
}

#[test]
fn test_changes_are_recorded_as_shown() {
    let old = StoreEvent {
        starts_at: in_madrid(DateTime::constant(2026, 10, 10, 17, 0, 0, 0)),
        entry_fee: Some(Money::new(500, "EUR")),
        ..store_event(101)
    };
    let new = StoreEvent {
        starts_at: in_madrid(DateTime::constant(2026, 10, 11, 18, 0, 0, 0)),
        entry_fee: Some(Money::new(0, "EUR")),
        cancelled: true,
        ..store_event(101)
    };
    assert_eq!(
        store_event_changes(&old, &new),
        [
            FieldChange::new(
                "starts_at",
                "Sat 10 Oct 2026 17:00",
                "Sun 11 Oct 2026 18:00"
            ),
            FieldChange::new("entry_fee", "€5", "Free"),
            FieldChange::new("cancelled", "no", "yes"),
        ]
    );
}

#[test]
fn test_store_name_and_coordinates_are_not_tracked_changes() {
    let old = store_event(101);
    let renamed = StoreEvent {
        store_name: "Renamed".to_owned(),
        coordinates: None,
        ..store_event(101)
    };
    assert!(store_event_changes(&old, &renamed).is_empty());
}

#[test]
fn test_the_opening_is_shown_on_this_pcs_clock_as_in_the_alert_and_the_start_on_the_stores() {
    let opens = utc(DateTime::constant(2026, 10, 8, 9, 0, 0, 0));
    let event = StoreEvent {
        registration_opens_at: Some(opens),
        starts_at: in_madrid(DateTime::constant(2026, 10, 10, 17, 0, 0, 0)),
        ..store_event(101)
    };
    let shown: BTreeMap<&str, String> = stored_fields(&event).into_iter().collect();
    let local = opens.to_zoned_datetime(TimeZone::system());
    let clock = format!("{:02}:{:02}", local.hour(), local.minute());
    assert!(shown["registration_opens_at"].ends_with(&clock));
    assert!(shown["starts_at"].ends_with("17:00"));
    let same = StoreEvent {
        registration_opens_at: Some(opens),
        starts_at: event.starts_at.clone(),
        ..store_event(101)
    };
    assert!(store_event_changes(&event, &same).is_empty());
}

#[test]
fn test_no_opening_has_no_shown_time() {
    let shown: BTreeMap<&str, String> = stored_fields(&store_event(101)).into_iter().collect();
    assert_eq!(shown["registration_opens_at"], "");
}

#[test]
fn unit_the_fields_are_reported_in_their_order_with_the_opening_on_the_clock_given() {
    let event = StoreEvent {
        registration_opens_at: Some(utc(DateTime::constant(2026, 10, 8, 9, 0, 0, 0))),
        capacity: None,
        lottery: true,
        ..store_event(101)
    };
    let tokyo = TimeZone::get("Asia/Tokyo").expect("Tokyo");
    let fields = stored_fields_in(&event, &tokyo);
    assert_eq!(fields.clone().map(|(name, _)| name), STORE_EVENT_FIELDS);
    assert_eq!(fields[4].1, "");
    assert_eq!(fields[5].1, "yes");
    assert_eq!(fields[6].1, "Thu 08 Oct 2026 18:00");
    let later = StoreEvent {
        registration_opens_at: Some(utc(DateTime::constant(2026, 10, 8, 10, 0, 0, 0))),
        ..event.clone()
    };
    assert_eq!(
        store_event_changes_in(&event, &later, &tokyo),
        [FieldChange::new(
            "registration_opens_at",
            "Thu 08 Oct 2026 18:00",
            "Thu 08 Oct 2026 19:00"
        )]
    );
}

#[test]
fn unit_an_event_fetched_twice_is_matched_twice_and_a_new_one_added_twice() {
    let stored = stored(&[(store_event(1), false)]);
    let diff = diff_store_events(
        &stored,
        &[
            store_event(1),
            store_event(1),
            store_event(2),
            store_event(2),
        ],
        always,
    );
    assert_eq!(diff.matched.len(), 2);
    assert_eq!(diff.added.len(), 2);
    assert!(diff.removed.is_empty());
}

#[test]
fn unit_a_moment_the_language_cant_show_is_left_as_stored_with_an_error() {
    // a stored start always names a time of day; were the language's style to need one it doesn't have, the stored
    // text is shown as it is and the failure is logged, never swallowed
    let translator = bounty_board_i18n::Translator::bundled();
    let day = bounty_board_i18n::Moment::Date(jiff::civil::date(2026, 10, 10));
    let (shown, logs) = bounty_board_core::log_capture::logs(|| {
        crate::fields::shown_when(&translator, day, "Sat 10 Oct 2026 17:00")
    });
    assert_eq!(shown, "Sat 10 Oct 2026 17:00");
    assert_eq!(logs.lines().count(), 1, "{logs}");
    assert!(
        logs.contains(
            "ERROR bounty_board::stores: the moment Sat 10 Oct 2026 17:00 can't be shown: date style \"weekday_date_time\" needs a time of day"
        ),
        "{logs}"
    );
    let moment = bounty_board_i18n::Moment::DateTime(DateTime::constant(2026, 10, 10, 17, 0, 0, 0));
    let (shown, logs) = bounty_board_core::log_capture::logs(|| {
        crate::fields::shown_when(&translator, moment, "Sat 10 Oct 2026 17:00")
    });
    assert_eq!(shown, "Sat 10 Oct 2026 17:00");
    assert!(logs.is_empty(), "{logs}");
}

#[test]
fn unit_removed_events_are_listed_by_ascending_id() {
    // Python's order was the stored rows' (ascending ID in practice); the port promises it
    let events: Vec<(StoreEvent, bool)> = [30, 4, 1000, 17]
        .into_iter()
        .map(|id| (store_event(id), false))
        .collect();
    let diff = diff_store_events(&stored(&events), &[store_event(17)], always);
    assert_eq!(diff.removed, [4, 30, 1000]);
}
