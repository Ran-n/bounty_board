/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:15.009117
+ Revised: 	2026/12/20 16:03:44.766230
*/

//! Which pages a tab reads, and which details it remembers open.

use crate::testing::{store_event, store_event_details};
use crate::{
    COUNT_FRESH_FOR, Listed, PageReads, ReadProblem, StoreEvent, StoreEventDetails, open_details,
};
use bounty_board_core::failures::SourceError;
use bounty_board_core::testing::start;
use bounty_board_i18n::Translator;
use bounty_board_settings::view_state::StoreFilters;
use jiff::{SignedDuration, Timestamp};

fn after(minutes: i64) -> Timestamp {
    start()
        .checked_add(SignedDuration::from_mins(minutes))
        .expect("in range")
}

fn listed(event: &StoreEvent, now: Timestamp) -> Listed<'_> {
    Listed {
        event,
        removed_at: None,
        now,
    }
}

fn page(read_at: Option<Timestamp>) -> StoreEventDetails {
    StoreEventDetails {
        read_at,
        ..store_event_details(1)
    }
}

fn down() -> ReadProblem {
    ReadProblem::Source(SourceError::Unreachable("offline".to_owned()))
}

#[test]
fn unit_only_an_event_that_can_still_be_entered_is_read_for_its_count() {
    let reads = PageReads::default();
    let event = store_event(1);
    assert!(reads.count_due(&listed(&event, start()), None));
    let removed = Listed {
        removed_at: Some(start()),
        ..listed(&event, start())
    };
    assert!(!reads.count_due(&removed, None));
    let cancelled = StoreEvent {
        cancelled: true,
        ..store_event(1)
    };
    assert!(!reads.count_due(&listed(&cancelled, start()), None));
    let begun = event
        .starts_at
        .timestamp()
        .checked_add(SignedDuration::from_secs(1))
        .expect("in range");
    assert!(!reads.count_due(&listed(&event, begun), None));
}

#[test]
fn unit_a_count_is_read_again_once_it_is_a_quarter_of_an_hour_old() {
    let reads = PageReads::default();
    let event = store_event(1);
    let read = page(Some(start()));
    let fresh = COUNT_FRESH_FOR.as_mins();
    assert!(!reads.count_due(&listed(&event, after(fresh - 1)), Some(&read)));
    assert!(reads.count_due(&listed(&event, after(fresh)), Some(&read)));
}

#[test]
fn unit_a_page_being_read_or_just_failed_is_not_asked_for_again() {
    let mut reads = PageReads::default();
    let event = store_event(1);
    reads.begin(1);
    assert!(reads.is_reading(1) && !reads.is_reading(2));
    assert!(!reads.count_due(&listed(&event, start()), None));
    assert!(!reads.details_due(1, None));
    reads.end(1, Err(down()), start());
    assert!(!reads.is_reading(1));
    assert!(matches!(reads.problem(1), Some(ReadProblem::Source(_))));
    assert!(!reads.count_due(&listed(&event, after(14)), None));
    assert!(reads.count_due(&listed(&event, after(15)), None));
    assert!(
        !reads.details_due(1, None),
        "left open, it waits for Try again"
    );
    reads.begin(1);
    assert!(reads.problem(1).is_none(), "tried again: not failed yet");
    reads.end(1, Ok(()), after(15));
    assert!(reads.problem(1).is_none());
    assert!(!reads.details_due(1, Some(&page(None))), "read already");
}

#[test]
fn unit_a_problem_is_said_in_words() {
    let tr = Translator::bundled();
    tr.choose("en");
    assert_eq!(
        ReadProblem::Bug.text_in(&tr),
        "Something went wrong inside the app. The details are in the log."
    );
    assert!(!down().text_in(&tr).is_empty());
}

#[test]
fn unit_details_open_in_two_steps_and_close_both() {
    let mut filters = StoreFilters::default();
    open_details::open(&mut filters, 1);
    assert!(open_details::is_open(&filters, 1) && !open_details::shows_more(&filters, 1));
    open_details::show_more(&mut filters, 1);
    open_details::show_more(&mut filters, 1);
    assert_eq!(filters.more_details, [1]);
    assert!(open_details::shows_more(&filters, 1));
    open_details::hide_more(&mut filters, 1);
    assert!(open_details::is_open(&filters, 1) && !open_details::shows_more(&filters, 1));
    open_details::show_more(&mut filters, 1);
    open_details::close(&mut filters, 1);
    assert!(filters.open_details.is_empty() && filters.more_details.is_empty());
}

#[test]
fn unit_only_the_latest_opened_details_stay_remembered() {
    let most = i64::try_from(open_details::MAX_OPEN).expect("a small number");
    let mut filters = StoreFilters {
        open_details: (1000..1000 + most).collect(),
        ..StoreFilters::default()
    };
    open_details::open(&mut filters, 1);
    assert_eq!(filters.open_details.len(), open_details::MAX_OPEN);
    assert_eq!(filters.open_details.last(), Some(&1));
    assert!(!filters.open_details.contains(&1000));
}

/// The first of two reads to end used to say none was under way: "Refresh" took a click again while it spun.
#[test]
fn regression_an_event_is_being_read_until_its_last_read_ends() {
    let mut reads = PageReads::default();
    reads.begin(1); // for its card's count
    reads.begin(1); // for its details
    reads.end(1, Err(down()), start());
    assert!(reads.is_reading(1));
    reads.end(1, Ok(()), start());
    assert!(!reads.is_reading(1));
    assert!(reads.problem(1).is_none(), "the page is there");
    reads.end(1, Ok(()), start());
    assert!(!reads.is_reading(1));
}
