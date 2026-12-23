/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.622041
+ Revised: 	2026/12/23 15:00:17.818465
*/

//! TCG+ with two accounts, one per token (`FakeTcgPlusApi` of the Python `tests/fakes.py`).

use super::locked;
use crate::conditions::{EntryConditions, TcgPlusAccount};
use crate::outcome::{EntryOutcome, EntryResult};
use crate::ports::{ServerClock, TcgPlusAccountApi};
use crate::questionnaire::Answer;
use bounty_board_core::failures::SourceError;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};

/// A call made in place of the fake's own answer: (token, event ID, answers) → the answer.
pub type RegisterHook =
    Arc<dyn Fn(&FakeTcgPlusApi, &str, i64) -> Result<EntryResult, SourceError> + Send + Sync>;
/// Runs before a token is checked (to hold calls together in a test).
pub type CheckHook = Arc<dyn Fn(&str) + Send + Sync>;

/// What the fake TCG+ knows and answers: change it between calls.
pub struct TcgPlusState {
    pub accounts: BTreeMap<String, TcgPlusAccount>,
    /// Tokens TCG+ accepts.
    pub valid: BTreeSet<String>,
    /// An expired token to its renewal.
    pub renewals: BTreeMap<String, String>,
    pub conditions_for: BTreeMap<i64, EntryConditions>,
    pub answer: EntryResult,
    pub cancel_answer: EntryResult,
    /// Each account's entered events, by account ID.
    pub entries: BTreeMap<String, BTreeSet<i64>>,
    pub down: Option<SourceError>,
    /// (action, account name, event ID).
    pub calls: Vec<(String, String, i64)>,
    /// The answers sent with each event's latest register.
    pub answers_for: BTreeMap<i64, Vec<Answer>>,
    /// Answers to the next registers, one per call, before `answer` (which answers once these run out).
    pub answers: VecDeque<EntryResult>,
    /// What `server_clock` gives.
    pub clock: Option<ServerClock>,
    /// (read, account name, event ID; 0 for the entry list): the conditions and entry-list calls.
    pub reads: Vec<(String, String, i64)>,
    /// A renewed token TCG+ turns down at once.
    pub reject_renewed: bool,
    /// How many times it was asked to prepare for an entry.
    pub prepared: usize,
}

impl Default for TcgPlusState {
    fn default() -> Self {
        let accounts = BTreeMap::from([
            ("token-1".to_owned(), TcgPlusAccount::new("Ran", "bnid-1")),
            ("token-2".to_owned(), TcgPlusAccount::new("Ana", "bnid-2")),
        ]);
        Self {
            valid: accounts.keys().cloned().collect(),
            accounts,
            renewals: BTreeMap::new(),
            conditions_for: BTreeMap::new(),
            answer: EntryResult::new(EntryOutcome::Registered),
            cancel_answer: EntryResult::new(EntryOutcome::Cancelled),
            entries: BTreeMap::new(),
            down: None,
            calls: Vec::new(),
            answers_for: BTreeMap::new(),
            answers: VecDeque::new(),
            clock: None,
            reads: Vec::new(),
            reject_renewed: false,
            prepared: 0,
        }
    }
}

/// The fake TCG+.
#[derive(Default)]
pub struct FakeTcgPlusApi {
    pub state: Mutex<TcgPlusState>,
    /// Answers registers in place of the fake's own answer.
    pub register_hook: Mutex<Option<RegisterHook>>,
    /// Runs before every token check.
    pub check_hook: Mutex<Option<CheckHook>>,
}

impl FakeTcgPlusApi {
    /// Changes what the fake knows.
    pub fn with<R>(&self, change: impl FnOnce(&mut TcgPlusState) -> R) -> R {
        change(&mut locked(&self.state))
    }

    /// The registers sent, by account name.
    pub fn posts(&self) -> Vec<String> {
        self.with(|s| {
            s.calls
                .iter()
                .filter(|(action, _, _)| action == "register")
                .map(|(_, name, _)| name.clone())
                .collect()
        })
    }

    fn reachable(&self) -> Result<(), SourceError> {
        self.with(|s| s.down.clone()).map_or(Ok(()), Err)
    }

    /// The account of an accepted token.
    pub fn check(&self, token: &str) -> Result<TcgPlusAccount, SourceError> {
        let hook = locked(&self.check_hook).clone();
        if let Some(hook) = hook {
            hook(token);
        }
        self.reachable()?;
        self.with(|s| {
            if !s.valid.contains(token) {
                return Err(SourceError::SignedOut("token turned down".to_owned()));
            }
            Ok(s.accounts.get(token).cloned().unwrap_or_default())
        })
    }

    /// The fake's own answer to a register.
    pub fn answer_register(&self, token: &str, event_id: i64) -> Result<EntryResult, SourceError> {
        let account = self.check(token)?;
        Ok(self.with(|s| {
            s.calls
                .push(("register".to_owned(), account.player_name.clone(), event_id));
            let answer = s.answers.pop_front().unwrap_or_else(|| s.answer.clone());
            if answer.outcome.entered() {
                s.entries
                    .entry(account.account_id)
                    .or_default()
                    .insert(event_id);
            }
            answer
        }))
    }
}

impl TcgPlusAccountApi for FakeTcgPlusApi {
    fn renew(&self, token: &str) -> Result<String, SourceError> {
        self.reachable()?;
        self.with(|s| {
            let fresh = s
                .renewals
                .remove(token)
                .ok_or_else(|| SourceError::SignedOut("expired".to_owned()))?;
            let account = s.accounts.get(token).cloned().unwrap_or_default();
            s.accounts.insert(fresh.clone(), account);
            if !s.reject_renewed {
                s.valid.insert(fresh.clone());
            }
            Ok(fresh)
        })
    }

    fn account(&self, token: &str) -> Result<TcgPlusAccount, SourceError> {
        self.check(token)
    }

    fn conditions(&self, token: &str, event_id: i64) -> Result<EntryConditions, SourceError> {
        let account = self.check(token)?;
        Ok(self.with(|s| {
            s.reads
                .push(("conditions".to_owned(), account.player_name, event_id));
            s.conditions_for.get(&event_id).cloned().unwrap_or_default()
        }))
    }

    fn prepare(&self) -> Result<(), SourceError> {
        self.reachable()?;
        self.with(|s| s.prepared += 1);
        Ok(())
    }

    fn register(
        &self,
        token: &str,
        event_id: i64,
        answers: &[Answer],
    ) -> Result<EntryResult, SourceError> {
        self.with(|s| s.answers_for.insert(event_id, answers.to_vec()));
        let hook = locked(&self.register_hook).clone();
        match hook {
            Some(hook) => hook(self, token, event_id),
            None => self.answer_register(token, event_id),
        }
    }

    fn cancel(&self, token: &str, event_id: i64) -> Result<EntryResult, SourceError> {
        let account = self.check(token)?;
        Ok(self.with(|s| {
            s.calls
                .push(("cancel".to_owned(), account.player_name.clone(), event_id));
            if s.cancel_answer.outcome == EntryOutcome::Cancelled
                && let Some(entered) = s.entries.get_mut(&account.account_id)
            {
                entered.remove(&event_id);
            }
            s.cancel_answer.clone()
        }))
    }

    fn entered(&self, token: &str) -> Result<BTreeSet<i64>, SourceError> {
        let account = self.check(token)?;
        Ok(self.with(|s| {
            s.reads.push(("entered".to_owned(), account.player_name, 0));
            s.entries
                .get(&account.account_id)
                .cloned()
                .unwrap_or_default()
        }))
    }

    fn server_clock(&self) -> Option<ServerClock> {
        self.with(|s| s.clock)
    }
}
