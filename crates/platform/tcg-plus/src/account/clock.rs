/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.357166
+ Revised: 	2026/12/20 01:11:59.733172
*/

//! TCG+'s clock by its answers: each answer's `Date` header and when it arrived, kept per thread and per account,
//! so a thread reading it gets its own last answer's, never another thread's.

use super::TARGET;
use bounty_board_core::python::repr::quoted;
use bounty_board_entries::ServerClock;
use jiff::Timestamp;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

thread_local! {
    /// This thread's last answer's clock, by account (`None` when it had no readable `Date`).
    static LAST: RefCell<HashMap<u64, Option<ServerClock>>> = RefCell::new(HashMap::new());
}

/// Tells one account's clocks from another's.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// One account's clocks.
pub(crate) struct ServerClocks {
    id: u64,
}

impl ServerClocks {
    pub(crate) fn new() -> Self {
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Keeps the clock of an answer that just arrived on this thread, with this `Date` header.
    pub(crate) fn keep(&self, date: Option<&str>) {
        let clock = server_time(date);
        LAST.with(|last| last.borrow_mut().insert(self.id, clock));
    }

    /// The clock of this thread's last answer; `None` before any, or when it had no readable `Date`.
    pub(crate) fn last(&self) -> Option<ServerClock> {
        LAST.with(|last| last.borrow().get(&self.id).copied().flatten())
    }
}

impl Drop for ServerClocks {
    fn drop(&mut self) {
        // the other threads' entries go with their threads
        LAST.with(|last| last.borrow_mut().remove(&self.id));
    }
}

/// An answer's `Date` header as TCG+'s time, with the PC's time now; `None` without a readable one.
pub(crate) fn server_time(header: Option<&str>) -> Option<ServerClock> {
    let received = Timestamp::now();
    let Some(header) = header.filter(|header| !header.is_empty()) else {
        tracing::debug!(target: TARGET, "TCG+ answer without a Date header");
        return None;
    };
    match jiff::fmt::rfc2822::DateTimeParser::new().parse_timestamp(header) {
        Ok(server) => Some(ServerClock { server, received }),
        Err(_) => {
            tracing::debug!(target: TARGET, "TCG+ answer with an unreadable Date header {}", quoted(header));
            None
        }
    }
}
