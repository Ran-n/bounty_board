/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.528542
+ Revised: 	2026/12/20 15:43:35.555472
*/

//! Why something the tab asked for failed, and its words.

use bounty_board_alerts::DispatchError;
use bounty_board_core::failures::{Source, failure_text, unexpected_failure_text};
use bounty_board_entries::{EntryError, SignInWindowError};
use bounty_board_i18n::{t, t_with};
use bounty_board_players::PlayerError;
use bounty_board_ui_shared::background::JobError;

/// What a job of the tab ends in.
#[derive(Clone, Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error(transparent)]
    Player(#[from] PlayerError),
    #[error(transparent)]
    Entry(#[from] EntryError),
    #[error(transparent)]
    Dispatch(#[from] DispatchError),
}

/// Something failed that nobody foresaw, in words: the vault, or else a bug.
pub(crate) fn words(error: &JobError<Failure>) -> String {
    error.text(|error| match error {
        Failure::Entry(error) => unexpected_failure_text(error.cause()),
        Failure::Player(_) | Failure::Dispatch(_) => unexpected_failure_text(error),
    })
}

/// A session that could not be forgotten, in words.
pub(crate) fn sign_out_words(error: &JobError<Failure>) -> String {
    match error {
        JobError::Expected(Failure::Entry(EntryError::Vault(_))) => {
            t("settings.secret.save_failed")
        }
        other => words(other),
    }
}

/// Passes `result` on. A failure that is none of TCG+'s, its window's or the vault's is a bug and logged as one here:
/// what runs the job takes each of its errors for a foreseen one.
pub(crate) fn foreseen<T>(what: &str, result: Result<T, EntryError>) -> Result<T, EntryError> {
    result.inspect_err(|error| {
        if matches!(error, EntryError::Store(_) | EntryError::Panicked(_)) {
            tracing::error!(target: crate::TARGET, "{what}: {error:#}");
        }
    })
}

/// Why signing `player` in failed, in words; `handle_of` names the other players by their ID.
pub(crate) fn sign_in_words(
    error: &JobError<EntryError>,
    player: &str,
    handle_of: impl Fn(i64) -> Option<String>,
) -> String {
    let failed = |error: String| t_with("players.tcg_plus.failed", &[("error", &error)]);
    match error {
        JobError::Bug => failed(t("failure.bug")),
        JobError::Expected(EntryError::Window(SignInWindowError(_))) => {
            t("players.tcg_plus.window_failed")
        }
        JobError::Expected(error) if error.is_signed_out() => t("players.tcg_plus.token_refused"),
        JobError::Expected(EntryError::AccountTaken(other)) => {
            let other = handle_of(*other).unwrap_or_else(|| "?".to_owned());
            t_with(
                "players.tcg_plus.taken",
                &[("other", &other), ("player", &player)],
            )
        }
        JobError::Expected(error) => failed(failure_text(error.cause(), Source::TcgPlus)),
    }
}
