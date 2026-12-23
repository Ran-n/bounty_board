/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/19 22:51:09.757476
+ Revised: 	2026/12/21 14:16:46.733026
*/

//! What the tests share: the fake site's second page, the bug's words, page and tournament builders, a barrier
//! that breaks instead of hanging, and a panic caught with what it said.

use crate::problem::Problem;
use bounty_board_core::events::{EventPage, Regional};
use bounty_board_core::failures::{Source, SourceError};
use bounty_board_core::panics::panic_text;
use bounty_board_core::testing::{REG_URL, page, regional};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// The Treasure Cup page beside the Regionals one.
pub const OTHER: &str = "https://example.test/events/treasure-cup.html";
/// A new page of a later check.
pub const FEST: &str = "https://example.test/events/fest.html";
/// What a bug reads as.
pub const BUG: &str = "Something went wrong inside the app. The details are in the log.";
/// The official site unreachable, in words.
pub const SITE_DOWN: &str =
    "Couldn't reach the One Piece site. Check the internet connection and try again in a while.";
/// TCG+ unreachable during a store search, in words.
pub const STORE_DOWN: &str =
    "Store events: Couldn't reach TCG+. Check the internet connection and try again in a while.";
/// A problem that reads as `text` (a refusal's reason is said as it is); none for no text.
pub fn said(text: &str) -> Option<Problem> {
    (!text.is_empty()).then(|| Problem::new(SourceError::refused(text), Source::TcgPlus))
}

/// How long a test waits for another thread.
pub const WAIT: Duration = Duration::from_secs(5);

/// An event page at `url` titled `title` (the fakes' kind and period).
pub fn titled(url: &str, title: &str) -> EventPage {
    EventPage {
        title: title.to_owned(),
        ..page(url)
    }
}

/// An event page at `url` titled `title`, of `kind`.
pub fn kind_of(url: &str, title: &str, kind: &str) -> EventPage {
    EventPage {
        kind: kind.to_owned(),
        ..titled(url, title)
    }
}

/// The fakes' tournament at another organizer and venue.
pub fn at(organizer: &str, venue: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        venue: venue.to_owned(),
        ..regional()
    }
}

/// The fakes' tournament by `organizer` on `date_text`.
pub fn on(organizer: &str, date_text: &str) -> Regional {
    Regional {
        organizer: organizer.to_owned(),
        date_text: date_text.to_owned(),
        ..regional()
    }
}

/// The fakes' tournament on `date_text`.
pub fn dated(date_text: &str) -> Regional {
    Regional {
        date_text: date_text.to_owned(),
        ..regional()
    }
}

/// The one thing in `items` (Python's `[one] = items`); the test fails when there are none or more.
pub fn only<T>(items: impl IntoIterator<Item = T>) -> T {
    let mut items = items.into_iter();
    let one = items.next().expect("one, not none");
    assert!(items.next().is_none(), "one, not more");
    one
}

/// The Regionals page.
pub fn regionals_page() -> EventPage {
    page(REG_URL)
}

/// What `work` panicked with; the test fails when it didn't.
pub fn panic_of<T>(work: impl FnOnce() -> T) -> String {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(_) => panic!("it was expected to panic"),
        Err(payload) => panic_text(payload.as_ref()).to_owned(),
    }
}

/// Python's `threading.Barrier` with `wait(timeout=5)`: those who wait too long break it (and everyone waiting
/// at it), so work run one after another fails the test instead of hanging it.
pub struct Barrier {
    /// How many are waiting, which round it is, and whether it broke.
    state: Mutex<(usize, u64, bool)>,
    opened: Condvar,
    parties: usize,
}

impl Barrier {
    pub fn new(parties: usize) -> Self {
        Self {
            state: Mutex::new((0, 0, false)),
            opened: Condvar::new(),
            parties,
        }
    }

    /// Waits until `parties` are here, or panics (breaking it) after [`WAIT`].
    pub fn wait(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(!state.2, "the barrier broke");
        let round = state.1;
        state.0 += 1;
        if state.0 == self.parties {
            (state.0, state.1) = (0, round + 1);
            self.opened.notify_all();
            return;
        }
        let (mut state, _) = self
            .opened
            .wait_timeout_while(state, WAIT, |s| s.1 == round && !s.2)
            .unwrap_or_else(PoisonError::into_inner);
        if state.1 != round {
            return;
        }
        state.2 = true;
        self.opened.notify_all();
        panic!("the barrier broke");
    }

    /// Whether someone gave up waiting.
    pub fn broken(&self) -> bool {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).2
    }
}
