/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 13:04:06.015945
+ Revised: 	2026/12/15 13:04:06.015945
*/

//! Ported from `tests/domain/test_diff.py`, its second half: last year's edition of a tournament at the same venue
//! is a new tournament, not the old one coming back with a new date.

use super::diff::{at, dated, removed, stored};
use crate::diff::diff_regionals;
use crate::testing::regional;

const LAST_YEAR: &str = "November 28-29, 2025";

/// Last year's event (marked removed) at the same organizer + venue was paired by tier 2: the new edition came
/// out as a "back" alert with a date change instead of a new tournament.
#[test]
fn regression_removed_event_of_a_past_edition_is_not_paired_with_the_new_one_at_the_same_venue() {
    let d = diff_regionals(&[removed(1, dated(LAST_YEAR))], &[regional()]);
    assert!(d.matched.is_empty() && d.restored().is_empty() && d.removed.is_empty());
    assert_eq!(d.added, [regional()]);
}

#[test]
fn test_removed_event_with_a_later_or_overlapping_date_still_comes_back_with_a_date_change() {
    let old = removed(1, dated("November 28-29, 2026"));
    let d = diff_regionals(&[old], &[dated("November 29 - December 1, 2026")]);
    assert_eq!(d.restored().iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
    assert!(d.added.is_empty());
    let later = removed(2, dated("December 5-6, 2026"));
    let back = diff_regionals(&[later], &[regional()]);
    assert_eq!(
        back.restored().iter().map(|m| m.key).collect::<Vec<_>>(),
        [2]
    );
}

#[test]
fn test_removed_event_with_unreadable_dates_is_still_paired_by_tier_2() {
    let d = diff_regionals(&[removed(1, dated("TBA"))], &[regional()]);
    assert_eq!(d.restored().iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
}

#[test]
fn test_live_event_of_a_past_date_still_pairs_as_a_date_move() {
    let d = diff_regionals(&[stored(1, dated(LAST_YEAR))], &[regional()]);
    assert_eq!(d.changed().iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
    assert!(d.added.is_empty());
}

#[test]
fn test_past_edition_is_skipped_but_a_live_candidate_in_the_same_bucket_is_used() {
    let gone = removed(1, dated(LAST_YEAR));
    let live = stored(2, dated("October 3-4, 2026"));
    let d = diff_regionals(&[gone, live], &[regional()]);
    assert_eq!(d.matched.iter().map(|m| m.key).collect::<Vec<_>>(), [2]);
    assert!(d.added.is_empty() && d.removed.is_empty());
}

#[test]
fn test_removed_event_with_the_same_date_and_a_new_venue_is_still_restored_by_tier_3() {
    let d = diff_regionals(&[removed(1, at("Old Hall, Elx"))], &[regional()]);
    assert_eq!(d.restored().iter().map(|m| m.key).collect::<Vec<_>>(), [1]);
}
