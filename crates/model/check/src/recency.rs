/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:07.453257
+ Revised: 	2026/12/19 22:51:07.453257
*/

//! The NEW and CHANGED flags every view shows the same way: first seen, or last changed, within [`RECENT`].

use jiff::{SignedDuration, Timestamp};

/// How long something counts as NEW / CHANGED after it was first seen / last changed.
pub const RECENT: SignedDuration = SignedDuration::from_hours(7 * 24);

/// Whether `at` is at most [`RECENT`] before `now`.
pub fn within_recent(at: Timestamp, now: Timestamp) -> bool {
    now.duration_since(at) <= RECENT
}

/// NEW / CHANGED for views that carry when they were first seen and last changed.
pub trait Recency {
    fn first_seen(&self) -> Timestamp;

    fn last_changed_at(&self) -> Option<Timestamp>;

    fn is_new(&self, now: Timestamp) -> bool {
        within_recent(self.first_seen(), now)
    }

    fn is_changed(&self, now: Timestamp) -> bool {
        self.last_changed_at()
            .is_some_and(|changed| within_recent(changed, now))
    }
}
