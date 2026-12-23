/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.241474
+ Revised: 	2026/12/16 03:56:12.564552
*/

//! Automatic entries: a player armed for a store event is entered on Bandai TCG+ by the app itself, the moment
//! registration opens (the Python `domain/auto_entries.py`).
//!
//! The rules here are pure, so they are tested without threads or clocks: when to read the event once more before
//! the opening ([`WARM_UP`]), when to send the entry by TCG+'s clock ([`fire_at`]), which answers are worth one more
//! try a second later ([`retry_worthy`]), and when an arm is dropped instead of fired ([`stale`]).
//!
//! TCG+'s clock is read from the `Date` header of its answers, which counts whole seconds: the server's time at
//! that moment lies anywhere in the second after it, so the middle of that second is taken ([`clock_offset`]). A
//! send half a second early only costs one retry; half a second late can lose the place.

use crate::conditions::EntryConditions;
use crate::outcome::{EntryOutcome, EntryResult};
use jiff::{SignedDuration, Timestamp};

/// How long before the opening the event is read again with each armed player's session (renewing it then, not
/// at the opening second) and TCG+'s clock is measured.
pub const WARM_UP: SignedDuration = SignedDuration::from_secs(90);
/// At most this many entry calls per player and opening: TCG+'s firewall locks every player out after a burst.
pub const FIRE_TRIES: u32 = 5;
/// Between one try and the next for a player TCG+ answered "too early".
pub const RETRY_GAP: SignedDuration = SignedDuration::from_secs(1);
/// For this long after the opening, "closed" is taken as "not open yet": TCG+'s caches may lag a moment.
pub const TOO_EARLY_GRACE: SignedDuration = SignedDuration::from_secs(10);
/// An opening missed (app closed, PC asleep) by less than this still fires when the app is back.
pub const LATE_LIMIT: SignedDuration = SignedDuration::from_hours(24);
/// The timer looks at the wall clock at least this often, so a PC waking from sleep can't miss an opening.
pub const MAX_SLEEP: SignedDuration = SignedDuration::from_secs(30);
pub const HALF_SECOND: SignedDuration = SignedDuration::from_millis(500);

/// Why an arm is dropped without firing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    Started,
    TooLate,
    Removed,
    Cancelled,
}

impl Dropped {
    /// As the Python enum's value, and the catalogs' `entry.auto_dropped_<name>` keys.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::TooLate => "too_late",
            Self::Removed => "removed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// A player armed for a store event; `armed_at` orders who is entered first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Armed {
    pub player_id: i64,
    pub event_id: i64,
    pub armed_at: Timestamp,
}

/// `moment` moved by `by`, held at the ends of time (only a moment years from now could reach them).
pub fn shifted(moment: Timestamp, by: SignedDuration) -> Timestamp {
    moment.saturating_add(by).unwrap_or(moment)
}

/// TCG+'s clock minus the PC's, from an answer's `Date` header (whole seconds) and when it arrived.
pub fn clock_offset(server_date: Timestamp, received_at: Timestamp) -> SignedDuration {
    shifted(server_date, HALF_SECOND).duration_since(received_at)
}

/// The PC's time at which TCG+'s clock reads `opens_at`.
pub fn fire_at(opens_at: Timestamp, offset: SignedDuration) -> Timestamp {
    shifted(opens_at, -offset)
}

pub fn warm_up_at(opens_at: Timestamp, offset: SignedDuration) -> Timestamp {
    shifted(fire_at(opens_at, offset), -WARM_UP)
}

/// Whether TCG+'s answer means "too early", so the same entry is sent again a second later.
pub fn retry_worthy(outcome: EntryOutcome, since_opening: SignedDuration) -> bool {
    match outcome {
        EntryOutcome::NotOpen => true,
        EntryOutcome::Closed => since_opening < TOO_EARLY_GRACE,
        _ => false,
    }
}

/// Why an arm can't fire any more (the event started, or its opening was missed too long ago), else `None`.
pub fn stale(opens_at: Option<Timestamp>, starts_at: Timestamp, now: Timestamp) -> Option<Dropped> {
    if starts_at <= now {
        return Some(Dropped::Started);
    }
    opens_at
        .filter(|opens| now.duration_since(*opens) > LATE_LIMIT)
        .map(|_| Dropped::TooLate)
}

/// Why a player can't be armed (or stay armed) for an event that `entry_blocker` found `blocked`; `None` when they
/// can: only an event not open yet, asking no questions, is armed.
pub fn arm_refusal(conditions: &EntryConditions, blocked: &EntryResult) -> Option<EntryResult> {
    if blocked.outcome != EntryOutcome::NotOpen {
        return Some(blocked.clone());
    }
    (!conditions.questionnaire.questions.is_empty())
        .then(|| EntryResult::new(EntryOutcome::ArmNeedsAnswers))
}
