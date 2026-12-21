/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/15 12:07:50.911636
+ Revised: 	2026/12/20 15:29:41.589518
*/

//! Entering players into store events on TCG+: entries and withdrawals, questionnaires, refusals in words, arming
//! ahead of the opening, the automatic entry timer and weekly rules (the TCG+ account and sign-in window ports).

pub mod alert_sink;
pub mod arming;
pub mod auto_entries;
pub mod auto_entry_rules;
pub mod chips;
pub mod conditions;
pub mod desk;
pub mod entry_text;
pub mod errors;
pub mod form;
pub mod outcome;
pub mod ports;
pub mod questionnaire;
pub mod rules;
pub mod signed_in;
pub mod store_entries;
pub mod timer;

#[cfg(any(test, feature = "test-support"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use alert_sink::{AlertSink, SinkError};
pub use arming::{AutoEntries, AutoEntryParts, RULES_QUIET, THREAD};
pub use auto_entries::{Armed, Dropped};
pub use auto_entry_rules::{AutoEntryRule, Match, RuleScope};
pub use chips::{ChipLook, PlayerChip, habit_text};
pub use conditions::{CLASH_WINDOW, EntryConditions, TcgPlusAccount, entry_blocker};
pub use desk::{EntryDesk, EntryRow, Lookups, Slot};
pub use entry_text::{outcome_text, problem_text};
pub use errors::EntryError;
pub use form::{Form, number_error_in};
pub use outcome::{EntryOutcome, EntryResult};
pub use ports::{
    Area, Arming, AutoEntryRuleStore, AutoEntryStore, EntryRules, ServerClock, Session,
    SignInWindow, SignInWindowError, TcgPlusAccountApi,
};
pub use questionnaire::{
    Answer, Question, QuestionKind, Questionnaire, Required, answered, missing_answers,
};
pub use rules::{AutoEntryRules, RETRY_AFTER, RuleParts};
pub use signed_in::EntryPlayers;
pub use store_entries::{Entering, EntryPorts, StoreEntries};
pub use timer::{AutoEntryTimer, TimerParts};

const TARGET: &str = "bounty_board::entries";
