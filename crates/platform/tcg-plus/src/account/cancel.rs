/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:22.332712
+ Revised: 	2026/12/20 01:11:59.500902
*/

//! Withdrawing an entry, and the entry list that says which IDs a withdraw may use.

use super::request::{Call, Failure};
use super::{CANCEL_REASON, ENTRIES_PAGE, MAX_ENTRY_PAGES, TARGET, TcgPlusAccounts};
use crate::source::ONE_PIECE_EN;
use crate::values::whole_number;
use bounty_board_core::failures::SourceError;
use bounty_board_core::python::values::{python_int, truthy};
use bounty_board_entries::{EntryOutcome, EntryResult};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

impl TcgPlusAccounts {
    pub(crate) fn withdrawing(&self, token: &str, event_id: i64) -> Result<EntryResult, Failure> {
        for target in self.cancel_targets(token, event_id)? {
            if let Some(result) = self.withdraw(token, target)? {
                return Ok(result);
            }
        }
        tracing::warn!(target: TARGET, "TCG+ event {event_id}: no cancel route for any of its IDs; cancel on the site");
        Ok(EntryResult::new(EntryOutcome::CancelOnSite))
    }

    /// Withdraw by one ID; `None` when TCG+ has no route for it.
    fn withdraw(&self, token: &str, target: i64) -> Result<Option<EntryResult>, Failure> {
        let path = format!("/user/{target}/register");
        let body = super::request::object(&[("cancel_reason", CANCEL_REASON.to_string())]);
        match self.write(&Call::delete(&path, token, body)) {
            Ok(_) => Ok(Some(EntryResult::new(EntryOutcome::Cancelled))),
            Err(Failure::Refused(refusal)) if refusal.no_route() => {
                tracing::info!(target: TARGET, "TCG+ has no cancel route for ID {target}");
                Ok(None)
            }
            Err(Failure::Refused(refusal)) => Ok(Some(refusal.result(self.translator))),
            Err(other) => Err(other),
        }
    }

    /// The IDs a cancel tries, in order: the event's entry's own `id` on the entry list when it differs from the
    /// event's, then the event's ID (the only one when the entry list doesn't show the event, or can't be read).
    ///
    /// An ID that belongs to another entry is left out (an entry ID that is another entered event's ID, the
    /// event's ID that is another entry's own `id`), so a cancel never hits another entry.
    fn cancel_targets(&self, token: &str, event_id: i64) -> Result<Vec<i64>, Failure> {
        let entries = match self.my_events(token) {
            Ok(entries) => entries,
            // the withdraw would be refused the same way
            Err(Failure::Source(SourceError::SignedOut(why))) => {
                return Err(Failure::Source(SourceError::SignedOut(why)));
            }
            // the entry list is only a safety check: the withdraw may work
            Err(error) => {
                let error = SourceError::from(error);
                tracing::warn!(
                    target: TARGET,
                    "TCG+ event {event_id}: entry list unreadable ({error}); trying the event's ID alone"
                );
                return Ok(vec![event_id]);
            }
        };
        let entries: Vec<&Map<String, Value>> =
            entries.iter().filter_map(Value::as_object).collect();
        targets(event_id, &entries)
    }

    /// The upcoming entries on TCG+, page by page.
    pub(crate) fn my_events(&self, token: &str) -> Result<Vec<Value>, Failure> {
        let mut found = Vec::new();
        for number in 0..MAX_ENTRY_PAGES {
            let query = format!(
                "selected_tab=1&game_title_id={ONE_PIECE_EN}&limit={ENTRIES_PAGE}&offset={}",
                number * ENTRIES_PAGE
            );
            let mut body = self.request(&Call::get("/user/my/event").token(token).query(query))?;
            let Some(Value::Array(events)) = body.remove("events") else {
                return Err(Failure::layout("TCG+ entries: no event list in the answer"));
            };
            let last = events.is_empty() || (number + 1) * ENTRIES_PAGE >= total(&body)?;
            found.extend(events);
            if last {
                return Ok(found);
            }
        }
        tracing::warn!(
            target: TARGET,
            "TCG+: more than {} entries; read only those",
            MAX_ENTRY_PAGES * ENTRIES_PAGE
        );
        Ok(found)
    }
}

/// How many entries the list says there are.
fn total(body: &Map<String, Value>) -> Result<i64, Failure> {
    whole_number(body.get("total"))
        .map_err(|error| Failure::layout(format!("TCG+ entries: {}", error.name_and_text())))
}

/// The IDs a cancel of `event_id` tries, given the entries on the list (see [`TcgPlusAccounts::cancel_targets`]).
fn targets(event_id: i64, entries: &[&Map<String, Value>]) -> Result<Vec<i64>, Failure> {
    let events: BTreeSet<i64> = entries.iter().filter_map(|e| entry_event(e)).collect();
    let (mut own, mut others) = (BTreeSet::new(), BTreeSet::new());
    for entry in entries {
        let id = whole_number(entry.get("id"))
            .map_err(|error| Failure::layout(format!("TCG+ entries: {}", error.name_and_text())))?;
        if entry_event(entry) == Some(event_id) {
            own.insert(id);
        } else {
            others.insert(id);
        }
    }
    let mut targets: Vec<i64> = own
        .into_iter()
        .filter(|id| *id != 0 && !events.contains(id))
        .collect();
    if others.contains(&event_id) {
        tracing::warn!(target: TARGET, "TCG+ event {event_id} is the entry ID of another entry; not used to cancel");
    } else {
        // never among the targets: those leave out every entered event's ID, this one included
        targets.push(event_id);
    }
    Ok(targets)
}

/// An entry's event ID (`event_id` when the entry has its own `id`).
pub(crate) fn event_id(entry: &Value) -> Option<i64> {
    entry_event(entry.as_object()?)
}

fn entry_event(entry: &Map<String, Value>) -> Option<i64> {
    let value = entry
        .get("event_id")
        .filter(|value| truthy(value))
        .or_else(|| entry.get("id"))?;
    python_int(value).ok()
}
