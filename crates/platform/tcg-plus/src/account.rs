/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.529914
+ Revised: 	2026/12/23 15:00:25.034899
*/

//! [`TcgPlusAccountApi`] for Bandai TCG+: the calls its own website makes for a signed-in player, read from that
//! site's code. The user signs in on the TCG+ site itself (Bandai Namco ID only sends players back to its own
//! registered pages), then hands the app the session token; these are the calls that token then drives:
//!
//! - `GET  /api/user/profile` → who the token belongs to (`player_name`);
//! - `GET  /api/user/register/refresh_token` → a fresh `user_token`;
//! - `GET  /api/user/event/{id}` and `.../before_application_questionnaire` → entry conditions and the questions
//!   asked before entering (`items`, each with its `type` from master data `input_type_en`);
//! - `POST /api/user/event/apply/{id}` with the answers (`questionnaire_items`) → entered (`team_status`
//!   "alternate winning" = waiting list), or `not_registered_address`;
//! - `DELETE /api/user/{id}/register` → entry withdrawn;
//! - `GET  /api/user/my/event?selected_tab=1` → the events entered.
//!
//! Every call carries the API version the site's script asks for (`X-Accept-Version: v1`). Since October 2026
//! TCG+ only routes the withdraw call for that version: without it, the answer is a 404 "no route". A cancel tries
//! the entry's own `id` from the entry list (next to the event's `event_id`) first, then the event's ID; when
//! neither has a route, the user is sent to the TCG+ page to cancel there. An ID that belongs to another entry
//! (an entry `id` equal to another entry's `event_id`, or the event's ID equal to another entry's own `id`) is
//! never used, so a cancel can't withdraw the wrong entry. Reads (GET) that failed for a moment are tried again
//! (the HTTP client's retries); writes are sent once, and one at a time.
//!
//! The token travels in the `X-Authentication` header. It is a JWT whose payload names the Bandai Namco ID
//! (`bnid.userID`), read without checking the signature only to tell accounts apart. A refusal comes as
//! `{"error": {"code": 400, "validations": {...}}}`, each validation being `"messageCode|{json}"`; [`refusals`]
//! turns the codes into an outcome of their own (new terms, already entered, an entry in another event within two
//! hours) or into words, never showing a bare code. Each answer goes as `{"id": "<question id>", "answer": ...,
//! "title": <question title>}`, sorted by id: the option's text for a choice, the ticked options joined with ","
//! for several, the typed text otherwise (read from the site's `sendAnswer`; TCG+ accepted it live on
//! 2026-10-28). A question type the app doesn't know, or follow-up questions (`sub_questions`, which depend on
//! earlier answers), leave the whole questionnaire to the TCG+ site. Tokens are never logged; answers are
//! counted, never logged.
//!
//! Each answer's `Date` header and when it arrived are kept per thread ([`TcgPlusAccounts::server_clock`]), so
//! the automatic entries can send at the opening second by TCG+'s own clock: a thread reading it gets its own
//! last answer's, never another thread's.
//!
//! [`refusals`]: crate::refusals

mod cancel;
pub(crate) mod clock;
mod conditions;
pub(crate) mod questionnaire;
pub(crate) mod refusal;
mod register;
mod request;
mod token;

pub use questionnaire::answer_items;
pub use refusal::TcgPlusRefusal;
pub use token::account_id;

use crate::api::API_BASE_URL;
use bounty_board_core::failures::SourceError;
use bounty_board_entries::{
    Answer, EntryConditions, EntryResult, ServerClock, TcgPlusAccount, TcgPlusAccountApi,
};
use bounty_board_http::Client;
use bounty_board_i18n::Translator;
use request::Call;
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::Duration;

/// The header the session token travels in.
pub const AUTH_HEADER: &str = "x-authentication";
/// The header naming the API version the site's script asks for with every call; some routes (the withdraw)
/// exist only in it.
pub const VERSION_HEADER: (&str, &str) = ("x-accept-version", "v1");
/// What the TCG+ site sends when a player cancels their own entry.
pub const CANCEL_REASON: i64 = 4;
/// Answers that, without JSON, come from TCG+'s firewall or rate limit rather than its API.
pub const BLOCKED_STATUSES: [u16; 2] = [403, 429];
/// The `team_status` of an entry on the waiting list.
pub const WAITING_LIST: &str = "alternate winning";
/// Entries read per page of the entry list.
pub const ENTRIES_PAGE: i64 = 100;
/// The most pages of the entry list read.
pub const MAX_ENTRY_PAGES: i64 = 5;
/// The fields at fault that mean new terms to accept on the site.
pub const TERMS: [&str; 2] = ["term_of_use", "privacy_policy"];
/// How long each step of a call may take.
pub const TIMEOUT: Duration = Duration::from_secs(30);

/// The log target of the account.
const TARGET: &str = "bounty_board::tcg_plus::account";

/// The user's TCG+ account, through the app's HTTP client.
pub struct TcgPlusAccounts {
    http: Client,
    base: String,
    translator: &'static Translator,
    timeout: Duration,
    /// The TCG+ app version the site sends with every entry, once read.
    app_version: Mutex<String>,
    /// Held while a write is out: one write at a time.
    writing: Mutex<()>,
    clock: clock::ServerClocks,
}

impl TcgPlusAccounts {
    pub fn new(http: Client) -> Self {
        Self::at(http, API_BASE_URL, bounty_board_i18n::shared())
    }

    /// The account under another API address, its refusals put in `translator`'s words (tests).
    pub fn at(http: Client, base: &str, translator: &'static Translator) -> Self {
        Self {
            http,
            base: base.to_owned(),
            translator,
            timeout: TIMEOUT,
            app_version: Mutex::default(),
            writing: Mutex::new(()),
            clock: clock::ServerClocks::new(),
        }
    }

    /// The same account with another limit on each step of a call (tests).
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

impl TcgPlusAccountApi for TcgPlusAccounts {
    fn renew(&self, token: &str) -> Result<String, SourceError> {
        let body = self.request(&Call::get("/user/register/refresh_token").token(token))?;
        Ok(token::field(&body, "user_token")?)
    }

    fn account(&self, token: &str) -> Result<TcgPlusAccount, SourceError> {
        let profile = self.request(&Call::get("/user/profile").token(token))?;
        let name = token::find_text(&Value::Object(profile), "player_name");
        Ok(TcgPlusAccount::new(name, account_id(token)))
    }

    fn prepare(&self) -> Result<(), SourceError> {
        self.version()?;
        Ok(())
    }

    fn conditions(&self, token: &str, event_id: i64) -> Result<EntryConditions, SourceError> {
        Ok(self.read_conditions(token, event_id)?)
    }

    fn register(
        &self,
        token: &str,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, SourceError> {
        Ok(self.entering(token, event_id, answers)?)
    }

    fn cancel(&self, token: &str, event_id: i64) -> Result<EntryResult, SourceError> {
        Ok(self.withdrawing(token, event_id)?)
    }

    fn entered(&self, token: &str) -> Result<BTreeSet<i64>, SourceError> {
        Ok(self
            .my_events(token)?
            .iter()
            .filter_map(cancel::event_id)
            .collect())
    }

    fn server_clock(&self) -> Option<ServerClock> {
        self.clock.last()
    }
}
