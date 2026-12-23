/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:56:58.988945
+ Revised: 	2026/12/15 12:56:58.988945
*/

//! The clock, injected so time-based rules are testable.

use jiff::{Timestamp, civil::Date, tz::TimeZone};

/// What time it is. Any `Fn() -> Timestamp` is a clock, as any callable was in the Python app.
pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
}

impl<F: Fn() -> Timestamp + Send + Sync> Clock for F {
    fn now(&self) -> Timestamp {
        self()
    }
}

/// The computer's clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        utc_now()
    }
}

/// The moment now.
pub fn utc_now() -> Timestamp {
    Timestamp::now()
}

/// The user's calendar date at `moment` (event dates on the site are local dates).
pub fn local_date(moment: Timestamp) -> Date {
    local_date_in(moment, &TimeZone::system())
}

/// The calendar date at `moment` in `zone`.
pub fn local_date_in(moment: Timestamp, zone: &TimeZone) -> Date {
    zone.to_datetime(moment).date()
}
