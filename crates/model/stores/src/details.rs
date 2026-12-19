/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 15:07:04.647800
+ Revised: 	2026/12/15 15:33:10.711158
*/

//! The full page of one store event, as the TCG+ app shows it: how many have entered out of how many places, how
//! places are given, when registration opens and closes, the game format, the store's conditions and notes, the
//! event's description, the store's phone and the changes TCG+ logged.
//!
//! Read on demand (one request per event) rather than with every search, so none of it is stored or tracked;
//! [`crate::StoreEvent`] stays what the alerts diff.

use jiff::Timestamp;

/// Where the event is in its life on TCG+ (its `status_id`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventStatus {
    Accepting,
    /// Registration is over; the event hasn't started.
    Closed,
    /// The lottery has picked who plays.
    Drawn,
    Running,
    Finished,
    Unknown,
}

impl EventStatus {
    /// Every status, in its life's order (`Unknown` last).
    pub const ALL: [Self; 6] = [
        Self::Accepting,
        Self::Closed,
        Self::Drawn,
        Self::Running,
        Self::Finished,
        Self::Unknown,
    ];

    /// The value the Python app gave it (`"accepting"`, ...).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepting => "accepting",
            Self::Closed => "closed",
            Self::Drawn => "drawn",
            Self::Running => "running",
            Self::Finished => "finished",
            Self::Unknown => "unknown",
        }
    }
}

/// One field the store changed, as TCG+ logged it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedChange {
    pub at: Timestamp,
    /// A `STORE_EVENT_FIELDS` name (or `end_date` / `registration_closes_at`) when known, else TCG+'s own item
    /// name in words.
    pub field: String,
    pub old: String,
    pub new: String,
}

/// Everything TCG+ shows on one event's page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent flags of the TCG+ page, as the Python dataclass holds them"
)]
pub struct StoreEventDetails {
    pub event_id: i64,
    pub status: EventStatus,
    /// Players entered so far.
    pub applicants: i64,
    /// `None` when the store hides it.
    pub capacity: Option<i64>,
    pub full: bool,
    pub lottery: bool,
    pub registration_opens_at: Option<Timestamp>,
    pub registration_closes_at: Option<Timestamp>,
    /// Game formats by name, e.g. "Constructed : Standard Regulation".
    pub formats: Vec<String>,
    /// Players per team; 1 for a singles event.
    pub team_size: i64,
    /// Who may play and with what, set by the organiser (e.g. a themed battle's allowed leaders).
    pub conditions: String,
    /// The store's own notes.
    pub notes: String,
    /// The event series' text, the same for every store running it.
    pub description: String,
    pub phone: String,
    pub banner_url: String,
    /// Players must prove who they are to enter or check in.
    pub identity_check: bool,
    /// Entry is taken at the store, not through TCG+.
    pub at_store_only: bool,
    pub changes: Vec<LoggedChange>,
    /// When the app read it from TCG+.
    pub read_at: Option<Timestamp>,
}

impl StoreEventDetails {
    /// Places still free; `None` when the capacity is hidden or places are drawn by lottery. Counts past an `i64`
    /// (TCG+ numbers are read as the nearest one) leave `i64::MAX` at most.
    pub fn places_left(&self) -> Option<i64> {
        let capacity = self.capacity?;
        if self.lottery {
            return None;
        }
        Some(if self.full {
            0
        } else {
            capacity.saturating_sub(self.applicants).max(0)
        })
    }
}
