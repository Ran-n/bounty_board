/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.318712
+ Revised: 	2026/12/16 03:56:12.643370
*/

//! What a TCG+ entry came to, in words (the Python `application/entry_text.py`): shared by the message shown after
//! a click on a player's chip and the automatic entry's alert, so both say it the same way.

use crate::errors::EntryError;
use crate::outcome::{EntryOutcome, EntryResult};
use bounty_board_core::failures::{Source, failure_text_in};
use bounty_board_i18n::Translator;
use bounty_board_stores::StoreEvent;

/// The event's start as the entry texts show it (`Sat 10 Oct · 18:30`), in the store's own time.
pub fn when_text(tr: &Translator, event: &StoreEvent) -> String {
    tr.format_date(event.starts_at.datetime().into(), "weekday_day_month_time")
        .unwrap_or_else(|error| unwritten(event, &error))
}

/// The event's start as stored, and the reason logged, when the language can't write it.
pub(crate) fn unwritten(event: &StoreEvent, error: &dyn std::error::Error) -> String {
    tracing::error!(target: crate::TARGET, "the entry date can't be written: {error}");
    event.starts_at.datetime().to_string()
}

/// The outcome of entering (or withdrawing) `handle` for the event, as one sentence, in `tr`'s language.
pub fn outcome_text_in(
    tr: &Translator,
    result: &EntryResult,
    handle: &str,
    event: &StoreEvent,
) -> String {
    let named = result.outcome == EntryOutcome::TimeClash && !result.detail.is_empty();
    let key = format!(
        "entry.outcome.{}{}",
        result.outcome.as_str(),
        if named { "_named" } else { "" }
    );
    let when = when_text(tr, event);
    tr.t(
        &key,
        &[
            ("name", &handle),
            ("store", &event.store_name),
            ("when", &when),
            ("detail", &result.detail),
        ],
    )
}

/// [`outcome_text_in`] in the language in use.
pub fn outcome_text(result: &EntryResult, handle: &str, event: &StoreEvent) -> String {
    outcome_text_in(bounty_board_i18n::shared(), result, handle, event)
}

/// A TCG+ request that failed, in words: signed out names the player, anything else is TCG+'s failure.
pub fn problem_text_in(tr: &Translator, error: &EntryError, handle: &str) -> String {
    if error.is_signed_out() {
        return tr.t("entry.signed_out", &[("name", &handle)]);
    }
    failure_text_in(tr, error.cause(), Source::TcgPlus)
}

/// [`problem_text_in`] in the language in use.
pub fn problem_text(error: &EntryError, handle: &str) -> String {
    problem_text_in(bounty_board_i18n::shared(), error, handle)
}
