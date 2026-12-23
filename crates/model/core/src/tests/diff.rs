/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:01.922602
+ Revised: 	2026/12/23 15:00:15.832480
*/

//! Ported from `tests/domain/test_diff.py`.

use crate::diff::{StoredPage, StoredRegional, diff_pages, diff_regionals};
use crate::events::{EventPage, FieldChange, Regional};
use crate::testing::{page, regional};
use proptest::prelude::*;
use std::collections::BTreeSet;

pub fn stored(id: i64, regional: Regional) -> StoredRegional {
    StoredRegional {
        id,
        regional,
        removed: false,
    }
}

pub fn removed(id: i64, regional: Regional) -> StoredRegional {
    StoredRegional {
        removed: true,
        ..stored(id, regional)
    }
}

fn with(organizer: &str, date_text: &str, venue: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        date_text: date_text.to_owned(),
        venue: venue.to_owned(),
        ..regional()
    }
}

pub fn dated(date_text: &str) -> Regional {
    Regional {
        date_text: date_text.to_owned(),
        ..regional()
    }
}

pub fn at(venue: &str) -> Regional {
    Regional {
        venue: venue.to_owned(),
        ..regional()
    }
}

#[test]
fn test_identical_regionals_are_unchanged() {
    let r = regional();
    let d = diff_regionals(&[stored(1, r.clone())], &[r]);
    assert!(
        d.added.is_empty()
            && d.removed.is_empty()
            && d.changed().is_empty()
            && d.restored().is_empty()
    );
    assert_eq!(d.matched.iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
}

#[test]
fn test_whitespace_and_case_do_not_break_identity() {
    let old = Regional {
        organizer: "PPG Event Management ".to_owned(),
        ..regional()
    };
    let new = Regional {
        organizer: "ppg event  management".to_owned(),
        ..regional()
    };
    let d = diff_regionals(&[stored(1, old)], &[new]);
    assert!(d.added.is_empty());
    assert_eq!(d.matched.iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
}

#[test]
fn test_date_change_is_detected_on_same_organizer_and_venue() {
    let (old, new) = (dated("November 28-29, 2026"), dated("December 5-6, 2026"));
    let d = diff_regionals(&[stored(7, old.clone())], std::slice::from_ref(&new));
    assert!(d.added.is_empty() && d.removed.is_empty());
    assert_eq!(d.changed()[0].key, 7);
    assert_eq!(
        d.changed()[0].changes,
        [FieldChange::new("date_text", old.date_text, new.date_text)]
    );
}

#[test]
fn test_venue_change_is_detected_on_same_organizer_and_date() {
    let (old, new) = (at("Old Hall, Elx, Spain"), at("New Hall, Alicante, Spain"));
    let d = diff_regionals(&[stored(3, old)], &[new]);
    let fields: Vec<&str> = d.changed()[0]
        .changes
        .iter()
        .map(|c| c.field.as_str())
        .collect();
    assert_eq!(fields, ["venue"]);
}

#[test]
fn test_link_and_note_changes_are_reported() {
    let new = Regional {
        link: "https://reg.test/2".to_owned(),
        registration_note: "Registration begins 2nd August".to_owned(),
        ..regional()
    };
    let d = diff_regionals(&[stored(1, regional())], &[new]);
    let fields: Vec<&str> = d.changed()[0]
        .changes
        .iter()
        .map(|c| c.field.as_str())
        .collect();
    assert_eq!(fields, ["link", "registration_note"]);
}

#[test]
fn test_new_and_removed() {
    let keep = regional();
    let gone = Regional {
        organizer: "NoHEROES".to_owned(),
        venue: "Munich".to_owned(),
        ..regional()
    };
    let fresh = Regional {
        organizer: "PECO".to_owned(),
        venue: "Rungis".to_owned(),
        ..regional()
    };
    let d = diff_regionals(
        &[stored(1, keep.clone()), stored(2, gone)],
        &[keep, fresh.clone()],
    );
    assert_eq!(d.added, [fresh]);
    assert_eq!(d.removed, [2]);
}

#[test]
fn test_both_date_and_venue_changed_counts_as_new_plus_removed() {
    let old = Regional {
        date_text: "November 28-29, 2026".to_owned(),
        venue: "A, Spain".to_owned(),
        ..regional()
    };
    let new = Regional {
        date_text: "December 5-6, 2026".to_owned(),
        venue: "B, France".to_owned(),
        ..regional()
    };
    let d = diff_regionals(&[stored(1, old)], std::slice::from_ref(&new));
    assert_eq!(d.added, [new]);
    assert_eq!(d.removed, [1]);
}

#[test]
fn test_removed_event_that_returns_is_restored_not_new() {
    let r = regional();
    let d = diff_regionals(&[removed(5, r.clone())], &[r]);
    assert!(d.added.is_empty());
    assert_eq!(d.restored().iter().map(|m| m.key).collect::<Vec<_>>(), [5]);
}

#[test]
fn regression_a_listed_event_pairs_before_a_removed_one_like_it() {
    let r = regional();
    let d = diff_regionals(&[removed(5, r.clone()), stored(6, r.clone())], &[r]);
    assert!(d.restored().is_empty() && d.removed.is_empty() && d.added.is_empty());
    assert_eq!(d.matched[0].key, 6);
}

#[test]
fn test_already_removed_events_are_not_removed_again() {
    let d = diff_regionals(&[removed(5, regional())], &[]);
    assert!(d.removed.is_empty());
}

#[test]
fn test_same_organizer_two_events_pair_one_to_one() {
    let london = with("Organized Play Events", "October 3-4, 2026", "London, UK");
    let bristol = with(
        "Organized Play Events",
        "November 21-22, 2026",
        "Bristol, UK",
    );
    let d = diff_regionals(
        &[stored(1, london.clone()), stored(2, bristol.clone())],
        &[bristol, london],
    );
    let mut keys: Vec<i64> = d.matched.iter().map(|m| m.key).collect();
    keys.sort_unstable();
    assert_eq!(keys, [1, 2]);
    assert!(d.changed().is_empty());
}

fn kept(page: &EventPage) -> StoredPage {
    StoredPage {
        page: page.clone(),
        removed: false,
    }
}

#[test]
fn test_pages_diff_added_changed_removed_restored() {
    let (a, b, c, d) = (page("u/a"), page("u/b"), page("u/c"), page("u/d"));
    let stored = [
        kept(&a),
        kept(&b),
        kept(&c),
        StoredPage {
            page: d.clone(),
            removed: true,
        },
    ];
    let renamed = EventPage {
        title: "New title".to_owned(),
        ..page("u/b")
    };
    let new = page("u/e");
    let result = diff_pages(&stored, &[a, renamed, d, new.clone()]);
    assert_eq!(result.added, [new]);
    assert_eq!(result.removed, ["u/c"]);
    let changed: Vec<(&str, Vec<&str>)> = result
        .changed()
        .iter()
        .map(|m| {
            (
                m.key.as_str(),
                m.changes.iter().map(|c| c.field.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(changed, [("u/b", vec!["title"])]);
    assert_eq!(
        result
            .restored()
            .iter()
            .map(|m| m.key.as_str())
            .collect::<Vec<_>>(),
        ["u/d"]
    );
}

#[test]
fn unit_a_page_read_twice_counts_once_with_its_last_value() {
    let first = page("u/a");
    let second = EventPage {
        title: "Second".to_owned(),
        ..page("u/a")
    };
    let result = diff_pages(
        &[kept(&first), kept(&first)],
        &[second.clone(), page("u/b"), first.clone()],
    );
    assert_eq!(result.added, [page("u/b")]);
    assert_eq!(result.matched.len(), 1);
    assert_eq!(result.matched[0].value, first);
    let only_new = diff_pages(&[], &[first, second.clone()]);
    assert_eq!(only_new.added, [second]);
}

fn regional_strategy() -> impl Strategy<Value = Regional> {
    (
        proptest::sample::select(vec!["A", "B", "C"]),
        proptest::sample::select(vec!["May 1, 2026", "June 2, 2026"]),
        proptest::sample::select(vec!["X", "Y"]),
    )
        .prop_map(|(organizer, date_text, venue)| with(organizer, date_text, venue))
}

fn numbered(items: &[Regional]) -> Vec<StoredRegional> {
    (0..)
        .zip(items)
        .map(|(id, r)| stored(id, r.clone()))
        .collect()
}

proptest! {
    #[test]
    fn property_every_item_is_accounted_for_exactly_once(
        stored_items in proptest::collection::vec(regional_strategy(), 0..=6),
        scraped in proptest::collection::vec(regional_strategy(), 0..=6),
    ) {
        let stored = numbered(&stored_items);
        let d = diff_regionals(&stored, &scraped);
        prop_assert_eq!(d.added.len() + d.matched.len(), scraped.len());
        prop_assert_eq!(d.removed.len() + d.matched.len(), stored.len());
        let keys: BTreeSet<i64> = d.matched.iter().map(|m| m.key).chain(d.removed.iter().copied()).collect();
        prop_assert_eq!(keys.len(), stored.len());
    }

    #[test]
    fn property_diff_against_itself_is_empty(items in proptest::collection::vec(regional_strategy(), 0..=6)) {
        let d = diff_regionals(&numbered(&items), &items);
        prop_assert!(d.added.is_empty() && d.removed.is_empty() && d.changed().is_empty());
    }

    #[test]
    fn property_every_scraped_event_is_matched_or_added_exactly_once(
        dates in proptest::collection::vec(
            proptest::sample::select(vec!["November 28-29, 2025", "November 28-29, 2026", "TBA"]), 0..=4),
        gone in any::<bool>(),
    ) {
        let stored: Vec<StoredRegional> = (0..)
            .zip(&dates)
            .map(|(id, d)| StoredRegional { id, regional: dated(d), removed: gone })
            .collect();
        let d = diff_regionals(&stored, &[regional()]);
        prop_assert_eq!(d.matched.len() + d.added.len(), 1);
        let keys: BTreeSet<i64> = d.matched.iter().map(|m| m.key).collect();
        prop_assert_eq!(keys.len(), d.matched.len());
    }
}
