/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.857243
+ Revised: 	2026/12/16 03:56:13.197620
*/

//! Reading every signed-in player's entries from TCG+.

use super::world::{Wired, ana_account, ran_account};
use crate::testing::GetHook;
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::stop::StopSignal;
use bounty_board_settings::SecretVaultError;
use bounty_board_settings::ports::tcg_plus_token;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

fn entries_of(pairs: &[(&str, &[i64])]) -> BTreeMap<String, BTreeSet<i64>> {
    pairs
        .iter()
        .map(|(account, events)| ((*account).to_owned(), events.iter().copied().collect()))
        .collect()
}

#[test]
fn test_refresh_reads_every_players_entries_and_says_whether_they_changed() {
    let w = Wired::new();
    w.keep(w.ran, "token-1", &ran_account());
    w.keep(w.ana, "token-2", &ana_account());
    assert_eq!(w.entries.entered(w.ran, 5), None);
    w.api
        .with(|s| s.entries = entries_of(&[("bnid-1", &[5]), ("bnid-2", &[6])]));
    assert!(w.entries.refresh(None));
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
    assert_eq!(w.entries.entered(w.ana, 6), Some(true));
    assert_eq!(w.entries.entered(w.ana, 5), Some(false));
    assert!(!w.entries.refresh(None));
}

#[test]
fn test_refresh_with_nobody_signed_in_does_nothing() {
    let w = Wired::new();
    assert!(!w.entries.refresh(None));
    assert_eq!(w.entries.entered(w.ran, 5), None);
}

#[test]
fn test_refresh_logs_tcg_plus_being_down_and_keeps_what_it_knew() {
    let w = Wired::signed_in();
    w.api.with(|s| s.entries = entries_of(&[("bnid-1", &[5])]));
    w.entries.refresh(None);
    w.api
        .with(|s| s.down = Some(SourceError::Unreachable("offline".to_owned())));
    let (changed, logged) = logs_at(tracing::Level::DEBUG, || w.entries.refresh(None));
    assert!(!changed);
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
    let said = format!("reading player {}'s TCG+ entries failed: offline", w.ran);
    assert!(logged.contains(&said), "{logged}");
}

#[test]
fn test_refresh_on_an_expired_session_signs_out() {
    let w = Wired::signed_in();
    w.api.with(|s| s.entries = entries_of(&[("bnid-1", &[5])]));
    w.entries.refresh(None);
    w.api.with(|s| s.valid = BTreeSet::new());
    assert!(w.entries.refresh(None));
    assert!(w.entries.accounts().unwrap().is_empty());
    assert_eq!(w.entries.entered(w.ran, 5), None);
}

#[test]
fn test_refresh_honours_the_stop_flag() {
    let w = Wired::signed_in();
    let stop = StopSignal::default();
    stop.set();
    w.api.with(|s| s.entries = entries_of(&[("bnid-1", &[5])]));
    assert!(!w.entries.refresh(Some(&stop)));
    assert_eq!(w.entries.entered(w.ran, 5), None);
}

#[test]
fn test_refresh_logs_an_unreadable_vault() {
    let w = Wired::signed_in();
    let hook: GetHook = Arc::new(|_, _| Some(Err(SecretVaultError("locked".to_owned()))));
    w.vault.hook(Some(hook));
    let (changed, logged) = logs_at(tracing::Level::DEBUG, || w.entries.refresh(None));
    assert!(!changed);
    assert!(
        logged.contains("reading the TCG+ sessions failed: locked"),
        "{logged}"
    );
}

/// A vault error on one player's token escaped `refresh` (documented as never raising) and the players after them
/// were never refreshed.
#[test]
fn regression_refresh_goes_on_when_one_players_session_cant_be_read() {
    let w = Wired::new();
    w.keep(w.ran, "token-1", &ran_account());
    w.keep(w.ana, "token-2", &ana_account());
    w.api
        .with(|s| s.entries = entries_of(&[("bnid-1", &[5]), ("bnid-2", &[6])]));
    // loaded; only the later reads of a token fail
    w.entries.accounts().unwrap();
    let ran_token = tcg_plus_token(w.ran);
    let hook: GetHook = Arc::new(move |name, _| {
        (name == ran_token).then(|| Err(SecretVaultError("locked".to_owned())))
    });
    w.vault.hook(Some(hook));
    let (changed, logged) = logs_at(tracing::Level::ERROR, || w.entries.refresh(None));
    assert!(changed);
    assert_eq!(w.entries.entered(w.ana, 6), Some(true));
    assert_eq!(w.entries.entered(w.ran, 5), None);
    let lines: Vec<&str> = logged
        .lines()
        .filter(|line| line.contains("session failed"))
        .collect();
    assert_eq!(lines.len(), 1, "{logged}");
    let line = lines[0];
    assert!(
        line.contains("ERROR") && line.contains("bounty_board::entries"),
        "{line}"
    );
    assert!(
        line.contains(&format!("player {}", w.ran)) && line.contains("locked"),
        "{line}"
    );
}
