/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.031317
+ Revised: 	2026/12/16 03:56:13.371695
*/

//! When an armed entry fires, by TCG+'s clock, and when it is tried again or dropped.

use crate::auto_entries::{
    HALF_SECOND, LATE_LIMIT, TOO_EARLY_GRACE, WARM_UP, arm_refusal, clock_offset, fire_at,
    retry_worthy, stale, warm_up_at,
};
use crate::{
    Dropped, EntryConditions, EntryOutcome, EntryResult, Question, QuestionKind, Questionnaire,
};
use jiff::{SignedDuration, Timestamp};
use proptest::prelude::*;

const SECOND: SignedDuration = SignedDuration::from_secs(1);

fn opens() -> Timestamp {
    "2026-11-22T09:00:00Z".parse().expect("an instant")
}

fn at(base: Timestamp, by: SignedDuration) -> Timestamp {
    base.checked_add(by).expect("in range")
}

fn starts() -> Timestamp {
    at(opens(), SignedDuration::from_hours(5 * 24))
}

#[test]
fn test_a_server_clock_ahead_fires_earlier_and_behind_later() {
    assert_eq!(fire_at(opens(), SECOND * 3), at(opens(), -SECOND * 3));
    assert_eq!(fire_at(opens(), -SECOND * 2), at(opens(), SECOND * 2));
    assert_eq!(
        warm_up_at(opens(), SECOND * 3),
        at(opens(), -SECOND * 3 - WARM_UP)
    );
}

#[test]
fn test_the_offset_takes_the_middle_of_the_header_second() {
    let received = opens();
    assert_eq!(
        clock_offset(at(received, SECOND * 2), received),
        SECOND * 2 + HALF_SECOND
    );
    assert_eq!(clock_offset(received, received), HALF_SECOND);
}

proptest! {
    #[test]
    fn property_firing_at_the_offset_lands_on_the_opening_by_the_server_clock(ms in -3_600_000_i64..=3_600_000) {
        let offset = SignedDuration::from_millis(ms);
        // the PC's time plus the offset is TCG+'s time
        prop_assert_eq!(at(fire_at(opens(), offset), offset), opens());
    }
}

#[test]
fn test_only_too_early_answers_are_tried_again() {
    let cases = [
        (EntryOutcome::NotOpen, SignedDuration::from_secs(30), true),
        (EntryOutcome::Closed, SignedDuration::from_secs(9), true),
        (
            EntryOutcome::Closed,
            TOO_EARLY_GRACE - SignedDuration::from_millis(1),
            true,
        ),
        (EntryOutcome::Closed, TOO_EARLY_GRACE, false),
        (EntryOutcome::Closed, SignedDuration::from_secs(11), false),
        (EntryOutcome::Registered, SignedDuration::ZERO, false),
        (EntryOutcome::TimeClash, SignedDuration::ZERO, false),
        (EntryOutcome::Refused, SignedDuration::ZERO, false),
    ];
    for (outcome, since, again) in cases {
        assert_eq!(retry_worthy(outcome, since), again, "{outcome:?} {since}");
    }
}

#[test]
fn test_an_arm_is_dropped_once_the_event_started_or_the_opening_is_a_day_gone() {
    assert_eq!(
        stale(Some(opens()), starts(), starts()),
        Some(Dropped::Started)
    );
    assert_eq!(
        stale(
            Some(opens()),
            starts(),
            at(opens(), SignedDuration::from_hours(23))
        ),
        None
    );
    assert_eq!(
        stale(Some(opens()), starts(), at(opens(), LATE_LIMIT)),
        None
    );
    assert_eq!(
        stale(Some(opens()), starts(), at(opens(), LATE_LIMIT + SECOND)),
        Some(Dropped::TooLate)
    );
    assert_eq!(stale(None, starts(), opens()), None);
}

#[test]
fn test_only_an_event_not_open_and_asking_nothing_can_be_armed() {
    let asks = EntryConditions {
        questionnaire: Questionnaire::new(
            vec![Question::new(1, QuestionKind::Text, "Deck?").required()],
            "",
        ),
        ..EntryConditions::default()
    };
    let plain = EntryConditions::default;
    let cases = [
        (plain(), EntryOutcome::NotOpen, None),
        (
            asks,
            EntryOutcome::NotOpen,
            Some(EntryOutcome::ArmNeedsAnswers),
        ),
        (plain(), EntryOutcome::AtStore, Some(EntryOutcome::AtStore)),
        (
            plain(),
            EntryOutcome::NeedsSite,
            Some(EntryOutcome::NeedsSite),
        ),
    ];
    for (conditions, blocked, refusal) in cases {
        let found =
            arm_refusal(&conditions, &EntryResult::new(blocked)).map(|result| result.outcome);
        assert_eq!(found, refusal, "{blocked:?}");
    }
}
