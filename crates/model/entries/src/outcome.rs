/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.368162
+ Revised: 	2026/12/20 15:29:42.282656
*/

//! What an entry (or a withdrawal) on Bandai TCG+ came to (`EntryOutcome` and `EntryResult` of the Python
//! `domain/store_entries.py`).

/// How entering or withdrawing a player went; [`EntryOutcome::as_str`] names it as the catalogs' keys do
/// (`entry.outcome.<name>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntryOutcome {
    Registered,
    /// The event was full; the user is on the waiting list.
    Waitlisted,
    /// TCG+ already lists the user's entry (made on the site, the phone app, or before the app knew).
    AlreadyEntered,
    /// The user's entry was withdrawn.
    Cancelled,
    /// TCG+ took no cancel from the app; the user cancels on the TCG+ page, in the app's TCG+ window.
    CancelOnSite,
    /// The TCG+ window closed and TCG+ still lists the user's entry.
    StillEntered,
    /// The store takes entries itself, not through TCG+.
    AtStore,
    NotOpen,
    Closed,
    EventCancelled,
    /// A step only the TCG+ site can do: a questionnaire the app can't show, team, identity check, new terms.
    NeedsSite,
    /// The event's questionnaire has required questions left unanswered.
    MissingAnswers,
    /// TCG+ wants the user's address in their profile first.
    NeedsAddress,
    /// The user is already entered in another event starting within 2 hours; TCG+ takes one entry per time slot.
    /// [`EntryResult::detail`] names that event when the app knows it.
    TimeClash,
    /// A cancel found no entry on TCG+ (cancelled elsewhere already, or never made).
    NotEntered,
    /// TCG+ said no; [`EntryResult::detail`] says why, in words.
    Refused,
    /// Not armed: the event asks a questionnaire, and answers are never kept to send at the opening.
    ArmNeedsAnswers,
}

impl EntryOutcome {
    /// Every outcome, in the Python enum's order.
    pub const ALL: [Self; 17] = [
        Self::Registered,
        Self::Waitlisted,
        Self::AlreadyEntered,
        Self::Cancelled,
        Self::CancelOnSite,
        Self::StillEntered,
        Self::AtStore,
        Self::NotOpen,
        Self::Closed,
        Self::EventCancelled,
        Self::NeedsSite,
        Self::MissingAnswers,
        Self::NeedsAddress,
        Self::TimeClash,
        Self::NotEntered,
        Self::Refused,
        Self::ArmNeedsAnswers,
    ];

    /// The outcome's name, as the Python enum's value (`"already_entered"`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Registered => "registered",
            Self::Waitlisted => "waitlisted",
            Self::AlreadyEntered => "already_entered",
            Self::Cancelled => "cancelled",
            Self::CancelOnSite => "cancel_on_site",
            Self::StillEntered => "still_entered",
            Self::AtStore => "at_store",
            Self::NotOpen => "not_open",
            Self::Closed => "closed",
            Self::EventCancelled => "event_cancelled",
            Self::NeedsSite => "needs_site",
            Self::MissingAnswers => "missing_answers",
            Self::NeedsAddress => "needs_address",
            Self::TimeClash => "time_clash",
            Self::NotEntered => "not_entered",
            Self::Refused => "refused",
            Self::ArmNeedsAnswers => "arm_needs_answers",
        }
    }

    /// Whether TCG+ has the entry: registered, on the waiting list, or entered already.
    pub fn entered(self) -> bool {
        matches!(
            self,
            Self::Registered | Self::Waitlisted | Self::AlreadyEntered
        )
    }

    /// Whether it is told as news, not as a problem.
    pub fn is_news(self) -> bool {
        matches!(
            self,
            Self::Registered
                | Self::Waitlisted
                | Self::AlreadyEntered
                | Self::Cancelled
                | Self::CancelOnSite
                | Self::NotEntered
        )
    }

    /// Whether the event's TCG+ page is opened after it, to finish there.
    pub fn finishes_on_site(self) -> bool {
        matches!(self, Self::NeedsSite | Self::NeedsAddress)
    }

    /// Whether the answers just sent stay on screen: the user can fix something and send them again.
    pub fn keeps_answers(self) -> bool {
        matches!(
            self,
            Self::Refused | Self::MissingAnswers | Self::NeedsAddress | Self::TimeClash
        )
    }
}

impl std::fmt::Display for EntryOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An outcome, with TCG+'s reason in words for a refusal (or the clashing entry for a time clash).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryResult {
    pub outcome: EntryOutcome,
    pub detail: String,
}

impl EntryResult {
    /// The outcome with no detail.
    pub fn new(outcome: EntryOutcome) -> Self {
        Self {
            outcome,
            detail: String::new(),
        }
    }

    /// The outcome with its detail.
    pub fn with_detail(outcome: EntryOutcome, detail: impl Into<String>) -> Self {
        Self {
            outcome,
            detail: detail.into(),
        }
    }
}

impl From<EntryOutcome> for EntryResult {
    fn from(outcome: EntryOutcome) -> Self {
        Self::new(outcome)
    }
}
