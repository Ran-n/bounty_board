/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:57:02.868012
+ Revised: 	2026/12/15 12:57:02.868012
*/

//! What the watcher knows about each event over time: when it was first seen, whether it has disappeared, and
//! when it last changed.

use crate::events::{EventPage, Regional};
use jiff::Timestamp;

/// An event page with its history.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedPage {
    pub page: EventPage,
    pub first_seen: Timestamp,
    pub removed_at: Option<Timestamp>,
    pub last_changed_at: Option<Timestamp>,
}

/// A tournament with its ID and history.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackedRegional {
    pub id: i64,
    pub regional: Regional,
    pub first_seen: Timestamp,
    pub removed_at: Option<Timestamp>,
    pub last_changed_at: Option<Timestamp>,
}
