/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:14.587364
+ Revised: 	2026/12/20 16:03:44.621963
*/

//! The reading of store events' TCG+ pages as a tab follows it (the Python `ui/views/store_details.py`): which are being
//! read, why the last read of one failed, and which are due. A card that can still be entered shows how many players
//! are in without opening anything, so its page is read when the card is shown, at most once per [`COUNT_FRESH_FOR`].

use crate::details::StoreEventDetails;
use crate::listed::Listed;
use bounty_board_core::failures::{Source, SourceError, failure_text_in};
use bounty_board_i18n::Translator;
use jiff::{SignedDuration, Timestamp};
use std::collections::BTreeMap;

/// How old a card's players-in count may get before showing the card reads its page again. Longer than the pages' own
/// few minutes: these reads happen for every card without a click, and TCG+ has blocked bursts of requests before.
/// "Refresh" in the details still reads it now.
pub const COUNT_FRESH_FOR: SignedDuration = SignedDuration::from_mins(15);

/// Why a page could not be read.
#[derive(Debug, Clone)]
pub enum ReadProblem {
    Source(SourceError),
    /// Something went wrong inside the app; the details are in the log.
    Bug,
}

impl ReadProblem {
    /// In words for the user, in `tr`'s language.
    pub fn text_in(&self, tr: &Translator) -> String {
        match self {
            Self::Source(error) => failure_text_in(tr, error, Source::TcgPlus),
            Self::Bug => tr.t("failure.bug", &[]),
        }
    }
}

#[derive(Debug)]
struct Failed {
    why: ReadProblem,
    at: Timestamp,
}

/// The reads of a tab's events.
#[derive(Debug, Default)]
pub struct PageReads {
    /// How many reads of an event are under way: its card's count and its details can ask for one each.
    reading: BTreeMap<i64, usize>,
    /// Why the last read of an event failed, until it is read again.
    failed: BTreeMap<i64, Failed>,
}

impl PageReads {
    pub fn is_reading(&self, event_id: i64) -> bool {
        self.reading.contains_key(&event_id)
    }

    /// Why the last read of the event failed; `None` unless it did.
    pub fn problem(&self, event_id: i64) -> Option<&ReadProblem> {
        self.failed.get(&event_id).map(|failed| &failed.why)
    }

    /// A read starts.
    pub fn begin(&mut self, event_id: i64) {
        *self.reading.entry(event_id).or_default() += 1;
        self.failed.remove(&event_id);
    }

    /// One read ended at `now`; the event is still being read while another is under way.
    pub fn end(&mut self, event_id: i64, read: Result<(), ReadProblem>, now: Timestamp) {
        let under_way = self.reading.remove(&event_id).unwrap_or(0);
        if under_way > 1 {
            self.reading.insert(event_id, under_way - 1);
        }
        match read {
            Ok(()) => self.failed.remove(&event_id),
            Err(why) => self.failed.insert(event_id, Failed { why, at: now }),
        };
    }

    /// Whether details left open in the last run are to be read: never read, and no read failed or under way.
    pub fn details_due(&self, event_id: i64, last: Option<&StoreEventDetails>) -> bool {
        last.is_none() && !self.is_reading(event_id) && !self.failed.contains_key(&event_id)
    }

    /// Whether the event's page is to be read for its card's count: it can still be entered, and was neither read nor
    /// failed to be within [`COUNT_FRESH_FOR`].
    pub fn count_due(&self, listed: &Listed<'_>, last: Option<&StoreEventDetails>) -> bool {
        let id = listed.event.id;
        let recent = |at: Timestamp| listed.now.duration_since(at) < COUNT_FRESH_FOR;
        if !listed.can_be_entered() || self.is_reading(id) {
            return false;
        }
        if self.failed.get(&id).is_some_and(|failed| recent(failed.at)) {
            return false;
        }
        // a page without a time of its own is as good as new
        last.is_none_or(|page| page.read_at.is_some_and(|at| !recent(at)))
    }
}
