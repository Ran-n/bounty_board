/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 04:46:16.396537
+ Revised: 	2026/12/19 23:14:37.032766
*/

//! The database file's name, store event time zones (Python's `test_defects.py`).

use super::store_events::{store_diff, stored_event};
use super::{Scratch, scratch_folder, t0};
use crate::Database;
use crate::zones::{zone, zone_name};
use bounty_board_stores::store_events::StoreEvent;
use bounty_board_stores::testing::{MADRID, store_event};
use jiff::ZonedDateTime;
use jiff::civil::DateTime;
use jiff::tz::{Offset, TimeZone};
use proptest::prelude::*;

#[test]
fn test_the_engine_opens_a_file_whose_name_has_url_characters() {
    for name in [
        "plain.db",
        "with space.db",
        "100%.db",
        "a#b&c=d.db",
        "ñandú.db",
    ] {
        let scratch = scratch_folder();
        let folder = scratch.path().join(name.replace(".db", ""));
        std::fs::create_dir(&folder).unwrap_or_else(|error| panic!("{error}"));
        let file = folder.join(name);
        drop(Database::open(&file).unwrap_or_else(|error| panic!("{name}: {error}")));
        let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        assert!(size > 0, "{name}");
        let mut names: Vec<String> = std::fs::read_dir(&folder)
            .unwrap_or_else(|error| panic!("{error}"))
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.ends_with("-wal") && !n.ends_with("-shm"))
            .collect();
        names.sort();
        assert_eq!(names, vec![name.to_owned()]);
    }
}

#[test]
fn test_the_engine_url_names_the_file_as_given() {
    let scratch = Scratch::new();
    assert_eq!(scratch.db.path(), scratch.folder.path().join("test.db"));
}

#[test]
fn test_the_module_docstring_says_why_foreign_keys_go_off() {
    let docs: String = include_str!("../migrate.rs")
        .lines()
        .filter(|line| line.starts_with("//!"))
        .collect();
    assert!(docs.contains("Foreign keys") && docs.contains("migration"));
}

fn offset(hours: i8, minutes: i8) -> TimeZone {
    let seconds = i32::from(hours) * 3600 + i32::from(minutes) * 60;
    TimeZone::fixed(Offset::from_seconds(seconds).unwrap_or_else(|error| panic!("{error}")))
}

fn at_five_pm(clock: TimeZone) -> ZonedDateTime {
    DateTime::constant(2026, 10, 10, 17, 0, 0, 0)
        .to_zoned_datetime(clock)
        .unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn regression_a_fixed_offset_store_event_keeps_its_clock() {
    for clock in [
        offset(2, 0),
        offset(-7, 0),
        offset(5, 30),
        offset(-3, -30),
        offset(13, 0),
    ] {
        let scratch = Scratch::new();
        let event = StoreEvent {
            starts_at: at_five_pm(clock.clone()),
            ..store_event(101)
        };
        store_diff(&scratch, std::slice::from_ref(&event), &[], t0());
        let got = stored_event(&scratch, 101);
        assert_eq!(got.starts_at, event.starts_at);
        assert_eq!(got.starts_at.offset(), event.starts_at.offset());
        assert!(got.starts_at.hour() == 17 && got == event, "{clock:?}");
    }
}

#[test]
fn test_utc_store_event_round_trips() {
    let scratch = Scratch::new();
    let event = StoreEvent {
        starts_at: at_five_pm(TimeZone::UTC),
        ..store_event(101)
    };
    store_diff(&scratch, std::slice::from_ref(&event), &[], t0());
    let got = stored_event(&scratch, 101);
    assert!(got == event && got.starts_at.offset() == Offset::UTC);
}

#[test]
fn test_an_iana_zone_still_round_trips() {
    let scratch = Scratch::new();
    store_diff(&scratch, &[store_event(101)], &[], t0());
    assert_eq!(
        stored_event(&scratch, 101)
            .starts_at
            .time_zone()
            .iana_name(),
        Some(MADRID)
    );
}

#[test]
fn test_zone_names_for_fixed_offsets() {
    let cases = [
        (offset(0, 0), "UTC"),
        (offset(2, 0), "+02:00"),
        (offset(-7, 0), "-07:00"),
        (offset(5, 30), "+05:30"),
    ];
    for (clock, name) in cases {
        let moment = DateTime::constant(2026, 1, 1, 0, 0, 0, 0)
            .to_zoned_datetime(clock)
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(zone_name(&moment), name);
    }
}

#[test]
fn unit_an_offset_with_seconds_is_named_in_whole_minutes_half_to_even() {
    for (seconds, name) in [
        (30, "UTC"),
        (90, "+00:02"),
        (-30, "UTC"),
        (-90, "-00:02"),
        (149, "+00:02"),
        (151, "+00:03"),
    ] {
        let clock = TimeZone::fixed(
            Offset::from_seconds(seconds).unwrap_or_else(|error| panic!("{error}")),
        );
        assert_eq!(zone_name(&at_five_pm(clock)), name, "{seconds}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn property_every_whole_minute_offset_round_trips_through_its_name(minutes in -(23 * 60 + 59)..=(23 * 60 + 59_i32)) {
        let clock = TimeZone::fixed(Offset::from_seconds(minutes * 60).unwrap_or_else(|error| panic!("{error}")));
        let moment = DateTime::constant(2026, 6, 1, 9, 30, 0, 0)
            .to_zoned_datetime(clock)
            .unwrap_or_else(|error| panic!("{error}"));
        let back = zone(&zone_name(&moment)).unwrap_or_else(|error| panic!("{error}"));
        prop_assert_eq!(moment.timestamp().to_zoned_datetime(back).offset(), moment.offset());
    }
}

#[test]
fn test_an_unknown_zone_name_is_still_an_error_not_utc() {
    let error = zone("Mars/Nowhere").expect_err("no such zone");
    assert!(error.to_string().contains("Nowhere"), "{error}");
}

#[test]
fn unit_an_offset_of_a_day_or_more_is_refused_as_python_refuses_it() {
    let error = zone("+24:00").expect_err("a day is too much");
    assert!(error.to_string().contains("strictly between"), "{error}");
    assert_eq!(
        zone("-23:59")
            .map(|clock| clock.to_fixed_offset().ok())
            .ok()
            .flatten(),
        Offset::from_seconds(-(23 * 3600 + 59 * 60)).ok()
    );
    assert_eq!(
        zone("UTC").map(|clock| clock.iana_name().map(str::to_owned)),
        Ok(Some("UTC".to_owned()))
    );
    for odd in ["+5:30", "+05-30", "05:30+", "+0a:30"] {
        assert!(zone(odd).is_err(), "{odd}");
    }
}
