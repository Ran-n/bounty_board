/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.466621
+ Revised: 	2026/12/20 02:48:22.281867
*/

//! The run log and counts fakes, the outcomes of a run, and the fake clock (`tests/fakes.py`'s part for the
//! base), which the crates above build their tests on.

use crate::clock::{Clock, SystemClock, local_date, local_date_in, utc_now};
use crate::store::{DataCounts, RunLog, RunOutcome, StatsStore, StoreError};
use crate::testing::{FakeClock, FixedStats, MemoryRunLog, start};
use jiff::{Span, Timestamp, civil::date, tz::TimeZone};

#[test]
fn unit_the_run_log_keeps_each_run_and_the_last_good_one() -> Result<(), StoreError> {
    let mut runs = MemoryRunLog::default();
    assert_eq!(runs.last()?, None);
    let first = runs.start(start())?;
    runs.finish(first, &RunOutcome::ok(), start())?;
    let second = runs.start(start())?;
    runs.finish(second, &RunOutcome::failed("Couldn't reach TCG+."), start())?;
    assert_eq!((first, second), (1, 2));
    assert_eq!(runs.last()?.map(|r| r.id), Some(2));
    assert_eq!(runs.last_successful()?.map(|r| r.id), Some(1));
    runs.start(start())?;
    assert_eq!(
        runs.last()?.map(|r| r.id),
        Some(2),
        "a running one is not the last"
    );
    let missing = runs.finish(9, &RunOutcome::ok(), start());
    assert_eq!(missing, Err(StoreError::Missing("run 9".into())));
    assert_eq!(missing.unwrap_err().to_string(), "not stored: run 9");
    Ok(())
}

#[test]
fn unit_the_counts_are_what_was_given() -> Result<(), StoreError> {
    let counts = DataCounts {
        tournaments: 3,
        unread_alerts: 1,
        ..DataCounts::default()
    };
    assert_eq!(FixedStats(counts).counts()?, counts);
    assert_eq!(
        StoreError::Failed("disk".into()).to_string(),
        "the database failed: disk"
    );
    Ok(())
}

#[test]
fn unit_the_fake_clock_moves_only_when_told_and_any_function_is_a_clock() {
    let clock = FakeClock::default();
    assert_eq!(clock.now(), start());
    clock.advance(Span::new().hours(2));
    assert_eq!(clock.now(), start() + Span::new().hours(2));
    clock.set(Timestamp::UNIX_EPOCH);
    assert_eq!(clock.now(), Timestamp::UNIX_EPOCH);
    let fixed = || start();
    assert_eq!(Clock::now(&fixed), start());
    assert!(SystemClock.now() <= utc_now());
}

#[test]
fn unit_the_local_date_is_the_date_where_the_user_is() {
    assert_eq!(local_date_in(start(), &TimeZone::UTC), date(2026, 10, 4));
    let tokyo_late = Timestamp::from_second(1_791_154_800).unwrap_or(Timestamp::UNIX_EPOCH); // 22:00 UTC
    assert_eq!(
        local_date_in(tokyo_late, &TimeZone::fixed(jiff::tz::offset(9))),
        date(2026, 10, 5)
    );
    let today = local_date(utc_now());
    assert!(today >= date(2026, 1, 1));
}
