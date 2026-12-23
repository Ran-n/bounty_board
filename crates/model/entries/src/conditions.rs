/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.293487
+ Revised: 	2026/12/16 03:56:12.617520
*/

//! What TCG+ says about entering one event, and whether the app may try (`EntryConditions`, `entry_blocker` and
//! `TcgPlusAccount` of the Python `domain/store_entries.py`).

use crate::outcome::{EntryOutcome, EntryResult};
use crate::questionnaire::Questionnaire;
use jiff::{SignedDuration, Timestamp};

/// How close two events' starts are when TCG+ takes only one of them (its `EVEventAppliedUser002`).
pub const CLASH_WINDOW: SignedDuration = SignedDuration::from_hours(2);

/// What TCG+ says about entering one event, read just before registering.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "TCG+'s own yes/no conditions of one event, each read as it is from its answer"
)]
pub struct EntryConditions {
    pub at_store: bool,
    pub event_cancelled: bool,
    /// Entered as a team of several players.
    pub team: bool,
    /// My Number card or face registration (Japan).
    pub identity_check: bool,
    pub questionnaire: Questionnaire,
    /// TCG+ lets this user apply right now.
    pub appliable: bool,
    pub opens_at: Option<Timestamp>,
}

impl Default for EntryConditions {
    fn default() -> Self {
        Self {
            at_store: false,
            event_cancelled: false,
            team: false,
            identity_check: false,
            questionnaire: Questionnaire::default(),
            appliable: true,
            opens_at: None,
        }
    }
}

impl EntryConditions {
    /// An ordinary event opening at `opens_at`.
    pub fn opening(opens_at: Timestamp) -> Self {
        Self {
            opens_at: Some(opens_at),
            ..Self::default()
        }
    }
}

/// Why the app can't register for this event, or `None` when it can try.
pub fn entry_blocker(conditions: &EntryConditions, now: Timestamp) -> Option<EntryResult> {
    let c = conditions;
    let outcome = if c.event_cancelled {
        EntryOutcome::EventCancelled
    } else if c.at_store {
        EntryOutcome::AtStore
    } else if c.team || c.identity_check || c.questionnaire.unsupported {
        EntryOutcome::NeedsSite
    } else if c.opens_at.is_some_and(|opens| now < opens) {
        EntryOutcome::NotOpen
    } else if !c.appliable {
        EntryOutcome::Closed
    } else {
        return None;
    };
    Some(EntryResult::new(outcome))
}

/// A TCG+ account a saved player is signed in as.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TcgPlusAccount {
    /// As TCG+ names the player.
    pub player_name: String,
    /// Bandai Namco ID of the account; empty when TCG+ didn't say. Tells two saved players' accounts apart.
    pub account_id: String,
}

impl TcgPlusAccount {
    pub fn new(player_name: impl Into<String>, account_id: impl Into<String>) -> Self {
        Self {
            player_name: player_name.into(),
            account_id: account_id.into(),
        }
    }

    /// An account whose ID TCG+ didn't give.
    pub fn named(player_name: impl Into<String>) -> Self {
        Self::new(player_name, "")
    }
}
