/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:10:41.962252
+ Revised: 	2026/12/15 18:44:25.441587
*/

//! Everything the app keeps about its licence ([`LicenceState`]), saved protected for this Windows account, and
//! how a clock set back is noticed.

use crate::state_json::WrittenForms;
use crate::status::Refusal;
use jiff::{SignedDuration, Timestamp};
use std::fmt;

/// A clock more than this behind the latest time seen, or set back more than this in all since the last check
/// (many small steps count together), counts as set back: the saved licence isn't trusted until an online check.
pub const ROLLBACK_TOLERANCE: SignedDuration = SignedDuration::from_hours(1);
/// Python's first moment, 0001-01-01T00:00:00Z, from the epoch.
const PYTHON_FIRST: SignedDuration = SignedDuration::from_secs(-62_135_596_800);
/// Just past Python's last moment, 9999-12-31T23:59:59.999999Z, from the epoch.
const PYTHON_PAST_LAST: SignedDuration = SignedDuration::from_secs(253_402_300_800);
/// What the device key and the token show as in the state's `Debug`.
pub const REDACTED: &str = "<redacted>";

/// Everything the app keeps about its licence.
///
/// Times are the system clock's, so a computer whose clock is simply wrong still works; tokens are judged by the
/// server's time ([`server_now`](Self::server_now)).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct LicenceState {
    /// The Ed25519 private key's 32-byte seed, base64url.
    pub device_key: Option<String>,
    pub activation: Option<String>,
    pub token: Option<String>,
    /// The latest time the system clock showed.
    pub latest_seen: Option<Timestamp>,
    /// The previous time it showed, to add up how far it is set back.
    pub last_seen: Option<Timestamp>,
    /// How far the clock was set back in all since the last successful check: many small steps back count like
    /// one big one.
    pub rewound_seconds: i64,
    /// Server time minus system-clock time at the last successful answer.
    pub clock_offset_seconds: i64,
    pub last_check: Option<Timestamp>,
    pub refusal: Option<Refusal>,
    /// When an expired licence ended, when the last token said so.
    pub refusal_at: Option<Timestamp>,
    /// How the loaded file wrote the fields the app holds differently, so an unchanged one is saved back as it
    /// was (see [`WrittenForms`]); never part of what the state is.
    pub written: WrittenForms,
}

impl fmt::Debug for LicenceState {
    /// Never shows the device key or the token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = |secret: &Option<String>| secret.as_ref().map(|_| REDACTED);
        f.debug_struct("LicenceState")
            .field("device_key", &hidden(&self.device_key))
            .field("token", &hidden(&self.token))
            .field("activation", &self.activation)
            .field("latest_seen", &self.latest_seen)
            .field("last_seen", &self.last_seen)
            .field("rewound_seconds", &self.rewound_seconds)
            .field("clock_offset_seconds", &self.clock_offset_seconds)
            .field("last_check", &self.last_check)
            .field("refusal", &self.refusal)
            .field("refusal_at", &self.refusal_at)
            .finish()
    }
}

impl LicenceState {
    /// Records a time the clock showed: a step back adds to `rewound_seconds`; the latest only moves forward.
    pub fn saw(&mut self, time: Timestamp) {
        self.rewound_seconds = self.rewound_seconds.saturating_add(self.step_back(time));
        self.last_seen = Some(time);
        self.latest_seen = Some(self.latest_seen.map_or(time, |latest| latest.max(time)));
    }

    /// How far, in seconds, the clock was set back in all, counting `now`.
    pub fn rewound_by(&self, now: Timestamp) -> i64 {
        self.rewound_seconds.saturating_add(self.step_back(now))
    }

    fn step_back(&self, time: Timestamp) -> i64 {
        self.last_seen
            .map_or(0, |last| (last.as_second() - time.as_second()).max(0))
    }

    /// Whether `now` is too far behind what was seen before to trust the saved licence.
    pub fn clock_set_back(&self, now: Timestamp) -> bool {
        let behind = self
            .latest_seen
            .is_some_and(|latest| now.duration_since(latest) < -ROLLBACK_TOLERANCE);
        behind || self.rewound_by(now) > ROLLBACK_TOLERANCE.as_secs()
    }

    /// The time by the server's clock, from the system clock and the difference last measured; a damaged
    /// difference counts as none: one that takes the time outside Python's years 1 to 9999, where the Python
    /// app's `now + timedelta(…)` overflows. A time past jiff's last moment (in the last day of year 9999) is held
    /// at that moment.
    pub fn server_now(&self, now: Timestamp) -> Timestamp {
        let shifted = now
            .as_duration()
            .checked_add(SignedDuration::from_secs(self.clock_offset_seconds));
        match shifted {
            Some(moment) if (PYTHON_FIRST..PYTHON_PAST_LAST).contains(&moment) => {
                Timestamp::from_duration(moment).unwrap_or(Timestamp::MAX)
            }
            _ => now,
        }
    }

    /// After the server vouched for the licence, `now` is the baseline again and its distance from the server's
    /// clock is measured anew, from the token's signed issue time (never the answer's unsigned `server_time`,
    /// which anything in between could change).
    pub fn accept_clock(&mut self, now: Timestamp, issued_at: i64) {
        self.last_check = Some(now);
        self.latest_seen = Some(now);
        self.last_seen = Some(now);
        self.rewound_seconds = 0;
        self.clock_offset_seconds = issued_at.saturating_sub(now.as_second());
    }
}
