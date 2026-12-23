/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:14.103659
+ Revised: 	2026/12/20 15:29:14.103659
*/

//! A store event as a list shows it at a moment, for what its card decides by itself.

use crate::store_events::StoreEvent;
use jiff::Timestamp;

/// The event, whether the store took it off TCG+, and what time it is.
#[derive(Debug, Clone, Copy)]
pub struct Listed<'a> {
    pub event: &'a StoreEvent,
    pub removed_at: Option<Timestamp>,
    pub now: Timestamp,
}

impl Listed<'_> {
    /// Whether the event is still to come: not removed, not cancelled and not started.
    pub fn can_be_entered(&self) -> bool {
        self.is_on() && self.event.starts_at.timestamp() >= self.now
    }

    /// Whether the store still runs it: neither removed nor cancelled.
    pub fn is_on(&self) -> bool {
        self.removed_at.is_none() && !self.event.cancelled
    }
}
