/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 01:56:39.302330
+ Revised: 	2026/12/20 01:56:39.302330
*/

//! Where an alert went, in words: a delivery's channel, and how a test notification went (the Python app's
//! `ui/formatting.py::channel_label` and `ui/views/test_result.py`).

use crate::{
    dispatch::DispatchResult,
    player_alerts::{DELIVERY_ARROW, RECIPIENT_SEPARATOR},
};
use bounty_board_core::words::Words;
use bounty_board_i18n::Translator;
use bounty_board_players::Player;
use jiff::tz::TimeZone;
use std::collections::BTreeMap;

/// The name shown for each player, by ID.
pub type PlayerNames = BTreeMap<i64, String>;

/// The names of the saved players in `players`.
pub fn player_names<'a>(players: impl IntoIterator<Item = &'a Player>) -> PlayerNames {
    let saved = players.into_iter();
    saved
        .filter_map(|player| Some((player.id?, player.handle())))
        .collect()
}

/// A delivery channel in words ("email" → "Email"), in the language in use.
///
/// A player's delivery lists the players by ID only ("email → #3, #4": names never reach the log or the
/// database), so each `#id` is shown as that player's name, or as "player #3" when they are unknown or gone.
/// Rows saved by older versions ("email → ana #3") keep their text as it was.
pub fn channel_label(channel: &str, names: &PlayerNames) -> String {
    channel_label_in(bounty_board_i18n::shared(), channel, names)
}

/// [`channel_label`] in `translator`'s language.
pub fn channel_label_in(translator: &Translator, channel: &str, names: &PlayerNames) -> String {
    let Some((head, rest)) = channel.split_once(DELIVERY_ARROW) else {
        return translator.label("channel", channel);
    };
    let recipients: Vec<String> = rest
        .split(RECIPIENT_SEPARATOR)
        .map(|piece| recipient(translator, piece, names))
        .collect();
    let head = translator.label("channel", head);
    format!(
        "{head}{DELIVERY_ARROW}{}",
        recipients.join(RECIPIENT_SEPARATOR)
    )
}

fn recipient(translator: &Translator, piece: &str, names: &PlayerNames) -> String {
    let id = piece
        .strip_prefix('#')
        .and_then(|id| id.parse::<i64>().ok());
    let Some(id) = id else {
        return piece.to_owned();
    };
    match names.get(&id) {
        Some(name) if !name.is_empty() => name.clone(),
        _ => translator.t("alerts.player_number", &[("id", &id)]),
    }
}

/// How a test notification went, the same way for yours and a player's: `Ok` says which channels took it, `Err`
/// which ones failed and why, or `nowhere` when none is on.
pub fn test_result(
    result: &DispatchResult,
    nowhere: &str,
    names: &PlayerNames,
) -> Result<String, String> {
    test_result_in(bounty_board_i18n::shared(), result, nowhere, names)
}

/// [`test_result`] in `translator`'s language.
pub fn test_result_in(
    translator: &Translator,
    result: &DispatchResult,
    nowhere: &str,
    names: &PlayerNames,
) -> Result<String, String> {
    if result.deliveries.is_empty() {
        return Err(nowhere.to_owned());
    }
    let label = |channel: &str| channel_label_in(translator, channel, names);
    let failures = result.failures();
    if failures.is_empty() {
        let channels = result
            .deliveries
            .iter()
            .map(|delivery| label(&delivery.channel));
        let channels = Words::new(translator, TimeZone::UTC).listed(channels);
        return Ok(translator.t("alerts.test_sent", &[("channels", &channels)]));
    }
    let failed: Vec<String> = failures
        .into_iter()
        .map(|delivery| format!("{}: {}", label(&delivery.channel), delivery.error))
        .collect();
    let failed = failed.join(&translator.t("common.sentence_separator", &[]));
    Err(translator.t("alerts.some_failed", &[("failures", &failed)]))
}
