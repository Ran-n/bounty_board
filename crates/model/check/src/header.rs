/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 10:57:27.291273
+ Revised: 	2026/12/20 11:52:10.793361
*/

//! What the window's header says of the checks: the one running, what is wrong, or how the last one went.

use bounty_board_core::store::{RunRecord, UnitOfWorkFactory};
use bounty_board_core::words::{Words, shorten};
use jiff::Timestamp;

use crate::scheduler::{Scheduler, SchedulerWork};

/// Characters of a failed check's error the header shows.
pub const STATUS_LENGTH: usize = 120;

/// What the database says of the checks and alerts, as last read.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckLog {
    pub last_run: Option<RunRecord>,
    pub unread: i64,
    /// When this was read.
    pub now: Timestamp,
}

/// What is being read now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Reading {
    #[default]
    Nothing,
    /// A full check.
    Everything,
    /// The product list on its own.
    Products,
    /// The store events on their own.
    Stores,
}

/// What the scheduler is doing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    pub reading: Reading,
    /// What is wrong now; empty when nothing is.
    pub last_error: String,
}

impl Activity {
    pub fn of<F>(scheduler: &Scheduler<F>) -> Self
    where
        F: UnitOfWorkFactory + 'static,
        F::Work: SchedulerWork,
    {
        let reading = if scheduler.checking() {
            Reading::Everything
        } else if scheduler.checking_products() {
            Reading::Products
        } else if scheduler.checking_stores() {
            Reading::Stores
        } else {
            Reading::Nothing
        };
        Self {
            reading,
            last_error: scheduler.last_error(),
        }
    }

    /// Whether something is being read: the header shows it goes on.
    pub fn busy(&self) -> bool {
        self.reading != Reading::Nothing
    }

    /// Whether a check can be asked for: not while a full one runs.
    pub fn may_check(&self) -> bool {
        self.reading != Reading::Everything
    }
}

/// How the status reads: plainly, as something to look at, or as something wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Notice,
    Wrong,
}

/// The header's status in `words`: what is being read, else what is wrong, else how the last check went. Nothing
/// while the log has not been read yet.
pub fn status(activity: &Activity, log: Option<&CheckLog>, words: &Words<'_>) -> (String, Tone) {
    let tr = words.translator();
    let running = match activity.reading {
        Reading::Everything => Some("shell.checking"),
        Reading::Products => Some("products.checking"),
        Reading::Stores => Some("stores.searching"),
        Reading::Nothing => None,
    };
    if let Some(key) = running {
        return (tr.t(key, &[]), Tone::Quiet);
    }
    if !activity.last_error.is_empty() {
        let values: [(&str, &dyn std::fmt::Display); 1] = [("error", &activity.last_error)];
        return (tr.t("shell.background_error", &values), Tone::Wrong);
    }
    log.map_or_else(
        || (String::new(), Tone::Quiet),
        |log| last_check(log, words),
    )
}

fn last_check(log: &CheckLog, words: &Words<'_>) -> (String, Tone) {
    let tr = words.translator();
    let finished = log.last_run.as_ref();
    let Some((run, outcome)) = finished.and_then(|run| Some((run, run.outcome.as_ref()?))) else {
        return (tr.t("shell.not_checked", &[]), Tone::Quiet);
    };
    let ago = words.relative_time(run.started_at, log.now);
    if !outcome.ok {
        let error = shorten(&outcome.error, STATUS_LENGTH);
        let values: [(&str, &dyn std::fmt::Display); 2] = [("ago", &ago), ("error", &error)];
        return (tr.t("shell.check_failed", &values), Tone::Wrong);
    }
    let mut parts = vec![
        tr.t("shell.checked", &[("ago", &ago)]),
        tr.tn("count.events", outcome.pages_found, &[]),
        tr.tn("count.tournaments", outcome.regionals_found, &[]),
    ];
    if outcome.store_events_found > 0 {
        parts.push(tr.tn("count.store_events", outcome.store_events_found, &[]));
    }
    let tone = if outcome.error.is_empty() {
        Tone::Quiet
    } else {
        parts.push(tr.t("shell.some_failed", &[]));
        Tone::Notice
    };
    (parts.join(" · "), tone)
}
