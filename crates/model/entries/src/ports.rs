/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.392847
+ Revised: 	2026/12/23 15:00:17.190705
*/

//! Ports of the store entries (the Python `application/ports/store_entries.py`, and the automatic entries'
//! repositories of `application/ports/store.py`): the user's own TCG+ account, the TCG+ window, and the arms and
//! rules kept in the database. `platform/` implements them (`platform/tcg-plus`, `platform/sign-in`,
//! `platform/database`).
//!
//! Signing in means handing over the account's session token (TCG+'s `userToken`): read from a sign-in window
//! ([`SignInWindow`]) once the user has signed in there, or copied from the TCG+ site by hand. The app never sees the
//! Bandai Namco ID password. Every other call needs that token, and the same window can show a TCG+ page signed in
//! with it, for what TCG+ only takes from its own site.

use crate::auto_entries::Armed;
use crate::auto_entry_rules::AutoEntryRule;
use crate::conditions::{EntryConditions, TcgPlusAccount};
use crate::outcome::EntryResult;
use crate::questionnaire::Answer;
use bounty_board_core::failures::SourceError;
use bounty_board_core::store::StoreError;
use jiff::Timestamp;
use std::collections::BTreeSet;

/// The TCG+ window can't be shown: it would not start, or its browser engine failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SignInWindowError(pub String);

/// A rectangle on the desktop, in screen pixels: where the app's window is, to open the sign-in window over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// Port: the TCG+ site in a window of the app's own.
pub trait SignInWindow: Send + Sync {
    /// Shows the TCG+ site in a window of its own, centred `over` the app, and waits for the user to sign in.
    ///
    /// The session token, or `None` when the window is closed first (by the user or [`SignInWindow::close`]).
    /// One window at a time.
    fn capture(&self, over: Option<Area>) -> Result<Option<String>, SignInWindowError>;

    /// Shows `url` on the TCG+ site in that window, signed in with `token`, until the user closes it.
    ///
    /// The token the site holds by then (TCG+ may have renewed it), or `None` when [`SignInWindow::close`] ended
    /// the window. Shares the one window with [`SignInWindow::capture`].
    fn visit(
        &self,
        token: &str,
        url: &str,
        over: Option<Area>,
    ) -> Result<Option<String>, SignInWindowError>;

    /// Closes the open window, if any, so `capture` or `visit` returns `None`. Safe at any time.
    fn close(&self);
}

/// A session token and the account it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub token: String,
    pub account: TcgPlusAccount,
}

/// TCG+'s time by an answer's `Date` header (whole seconds), and the PC's UTC time when that answer arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerClock {
    pub server: Timestamp,
    pub received: Timestamp,
}

/// Port: the user's own Bandai TCG+ account. A token TCG+ no longer accepts fails with
/// [`SourceError::SignedOut`].
pub trait TcgPlusAccountApi: Send + Sync {
    /// A fresh token for a still-valid session.
    fn renew(&self, token: &str) -> Result<String, SourceError>;

    /// Who the token belongs to.
    fn account(&self, token: &str) -> Result<TcgPlusAccount, SourceError>;

    /// What TCG+ says about entering the event, its questionnaire included.
    fn conditions(&self, token: &str, event_id: i64) -> Result<EntryConditions, SourceError>;

    /// Reads what every entry needs besides the event, so the entry itself is one call.
    fn prepare(&self) -> Result<(), SourceError> {
        Ok(())
    }

    /// Enters the event, with the answers to its questionnaire (none when it asks nothing).
    fn register(
        &self,
        token: &str,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, SourceError>;

    fn cancel(&self, token: &str, event_id: i64) -> Result<EntryResult, SourceError>;

    /// IDs of the upcoming events the user has entered.
    fn entered(&self, token: &str) -> Result<BTreeSet<i64>, SourceError>;

    /// TCG+'s time by its last answer on this thread; `None` before any answer, or when it had no readable
    /// `Date`.
    fn server_clock(&self) -> Option<ServerClock>;
}

/// The players armed to be entered in store events the moment registration opens.
pub trait AutoEntryStore {
    /// Every arm, in the order armed (who is entered first): by when armed, then player, then event.
    fn armed(&mut self) -> Result<Vec<Armed>, StoreError>;

    /// Arms the player for the store event; an arm already there keeps its place (its first `at`).
    fn arm(&mut self, player_id: i64, event_id: i64, at: Timestamp) -> Result<(), StoreError>;

    /// Removes the arm; nothing happens when there is none.
    fn disarm(&mut self, player_id: i64, event_id: i64) -> Result<(), StoreError>;
}

/// Each player's automatic entry rules, and the store events a player was disarmed for by hand.
pub trait AutoEntryRuleStore {
    /// Every player's rules, each player's in their card's order (by player, position, then ID).
    fn all(&mut self) -> Result<Vec<AutoEntryRule>, StoreError>;

    /// Adds the rule (no `id`) or replaces the stored one; returns it as stored. Replacing a rule that is gone is
    /// [`StoreError::Missing`].
    fn save(&mut self, rule: &AutoEntryRule) -> Result<AutoEntryRule, StoreError>;

    /// Deletes the rule; nothing happens when there is none.
    fn delete(&mut self, rule_id: i64) -> Result<(), StoreError>;

    /// The player was disarmed for the event by hand: no rule arms it again.
    fn skip(&mut self, player_id: i64, event_id: i64) -> Result<(), StoreError>;

    /// (player ID, store event ID) of every event a player was disarmed for by hand.
    fn skipped(&mut self) -> Result<BTreeSet<(i64, i64)>, StoreError>;
}

/// A unit of work with the arms (Python's `uow.auto_entries`).
pub trait Arming {
    fn auto_entries(&mut self) -> &mut dyn AutoEntryStore;
}

/// A unit of work with the rules (Python's `uow.auto_entry_rules`).
pub trait EntryRules {
    fn auto_entry_rules(&mut self) -> &mut dyn AutoEntryRuleStore;
}
