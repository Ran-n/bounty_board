/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.930210
+ Revised: 	2026/12/16 03:56:13.271310
*/

//! Signing each saved player in to their own TCG+ account (from the sign-in window or a pasted session token),
//! keeping the sessions apart, and finding them again after a restart.

use super::world::{Wired, ana_account, ran_account, signed_out};
use crate::ports::{Area, SignInWindowError};
use crate::{EntryError, TcgPlusAccount};
use bounty_board_core::failures::SourceError;
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn test_a_pasted_token_keeps_the_session_and_reads_entries() {
    let w = Wired::new();
    w.api
        .with(|s| s.entries = BTreeMap::from([("bnid-1".to_owned(), BTreeSet::from([5, 6]))]));
    assert_eq!(
        w.entries.sign_in_with_token(w.ran, "  token-1 \n").unwrap(),
        ran_account()
    );
    assert_eq!(w.token_of(w.ran), "token-1");
    assert_eq!(
        w.entries.accounts().unwrap(),
        BTreeMap::from([(w.ran, ran_account())])
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
    assert_eq!(w.entries.entered(w.ran, 7), Some(false));
    assert_eq!(w.entries.entered(w.ana, 5), None);
}

#[test]
fn test_entered_by_anyone_covers_every_signed_in_player() {
    let w = Wired::new();
    w.api.with(|s| {
        s.entries = BTreeMap::from([
            ("bnid-1".to_owned(), BTreeSet::from([5])),
            ("bnid-2".to_owned(), BTreeSet::from([6])),
        ]);
    });
    // nobody's entries read yet
    assert!(!w.entries.entered_by_anyone(5));
    w.entries.sign_in_with_token(w.ran, "token-1").unwrap();
    w.entries.sign_in_with_token(w.ana, "token-2").unwrap();
    let found: Vec<bool> = [5, 6, 7]
        .iter()
        .map(|id| w.entries.entered_by_anyone(*id))
        .collect();
    assert_eq!(found, [true, true, false]);
}

#[test]
fn test_two_players_two_accounts() {
    let w = Wired::new();
    assert_eq!(
        w.entries.sign_in_with_token(w.ran, "token-1").unwrap(),
        ran_account()
    );
    assert_eq!(
        w.entries.sign_in_with_token(w.ana, "token-2").unwrap(),
        ana_account()
    );
    let expected = BTreeMap::from([(w.ran, ran_account()), (w.ana, ana_account())]);
    assert_eq!(w.entries.accounts().unwrap(), expected);
}

#[test]
fn test_a_token_for_another_players_account_is_refused() {
    let w = Wired::signed_in();
    // token-1 is Ran's account
    let taken = w.entries.sign_in_with_token(w.ana, "token-1");
    assert!(
        matches!(taken, Err(EntryError::AccountTaken(id)) if id == w.ran),
        "{taken:?}"
    );
    assert_eq!(
        w.entries.accounts().unwrap(),
        BTreeMap::from([(w.ran, ran_account())])
    );
    assert_eq!(w.token_of(w.ana), "");
}

#[test]
fn test_signing_the_same_player_in_again_is_allowed() {
    let w = Wired::new();
    w.entries.sign_in_with_token(w.ran, "token-1").unwrap();
    assert_eq!(
        w.entries.sign_in_with_token(w.ran, "token-1").unwrap(),
        ran_account()
    );
}

#[test]
fn test_accounts_without_an_id_cant_be_compared_so_both_are_kept() {
    let w = Wired::new();
    w.api.with(|s| {
        s.accounts
            .insert("token-1".to_owned(), TcgPlusAccount::named("Ran"))
    });
    w.entries.sign_in_with_token(w.ran, "token-1").unwrap();
    w.entries.sign_in_with_token(w.ana, "token-2").unwrap();
    let ids: BTreeSet<i64> = w.entries.accounts().unwrap().into_keys().collect();
    assert_eq!(ids, BTreeSet::from([w.ran, w.ana]));
}

#[test]
fn test_a_token_is_not_kept_when_tcg_plus_is_down() {
    let w = Wired::new();
    w.api
        .with(|s| s.down = Some(SourceError::Unreachable("offline".to_owned())));
    let found = w.entries.sign_in_with_token(w.ran, "token-1");
    assert!(
        matches!(found, Err(EntryError::Source(SourceError::Unreachable(_)))),
        "{found:?}"
    );
    assert!(w.vault.values().is_empty());
}

#[test]
fn test_a_pasted_token_tcg_plus_refuses_is_not_kept() {
    let w = Wired::new();
    assert!(signed_out(w.entries.sign_in_with_token(w.ran, "nonsense")));
    assert!(w.vault.values().is_empty());
}

#[test]
fn test_the_sign_in_window_signs_the_player_in() {
    let w = Wired::new();
    w.api
        .with(|s| s.entries = BTreeMap::from([("bnid-1".to_owned(), BTreeSet::from([5]))]));
    let over = Area::new(10, 20, 800, 600);
    assert_eq!(
        w.entries.sign_in_with_window(w.ran, Some(over)).unwrap(),
        Some(ran_account())
    );
    assert_eq!(w.window.with(|s| s.opened.clone()), [Some(over)]);
    assert_eq!(w.token_of(w.ran), "token-1");
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_a_sign_in_window_closed_first_signs_nobody_in() {
    let w = Wired::new();
    w.window.with(|s| s.token = None);
    assert_eq!(w.entries.sign_in_with_window(w.ran, None).unwrap(), None);
    assert_eq!(w.window.with(|s| s.opened.clone()), [None]);
    assert!(w.vault.values().is_empty());
}

#[test]
fn test_a_sign_in_window_that_fails_says_so() {
    let w = Wired::new();
    w.window
        .with(|s| s.error = Some(SignInWindowError("no WebView2".to_owned())));
    let found = w.entries.sign_in_with_window(w.ran, None);
    assert!(matches!(found, Err(EntryError::Window(_))), "{found:?}");
    assert!(w.vault.values().is_empty());
}

#[test]
fn test_the_sign_in_window_refuses_another_players_account() {
    let w = Wired::signed_in();
    // the window reads Ran's token-1
    let found = w.entries.sign_in_with_window(w.ana, None);
    assert!(
        matches!(found, Err(EntryError::AccountTaken(_))),
        "{found:?}"
    );
    assert_eq!(w.token_of(w.ana), "");
}

#[test]
fn test_a_token_from_the_window_tcg_plus_refuses_is_not_kept() {
    let w = Wired::new();
    w.window.with(|s| s.token = Some("nonsense".to_owned()));
    assert!(signed_out(w.entries.sign_in_with_window(w.ran, None)));
    assert!(w.vault.values().is_empty());
}

#[test]
fn test_closing_the_sign_in_window() {
    let w = Wired::new();
    w.entries.close_sign_in_window();
    assert_eq!(w.window.with(|s| s.closed), 1);
}

#[test]
fn test_sign_out_forgets_only_that_player() {
    let w = Wired::new();
    w.keep(w.ran, "token-1", &ran_account());
    w.keep(w.ana, "token-2", &ana_account());
    w.api.with(|s| {
        s.entries = BTreeMap::from([
            ("bnid-1".to_owned(), BTreeSet::from([5])),
            ("bnid-2".to_owned(), BTreeSet::from([5])),
        ]);
    });
    w.entries.refresh(None);
    w.entries.sign_out(w.ran).unwrap();
    assert_eq!(
        w.entries.accounts().unwrap(),
        BTreeMap::from([(w.ana, ana_account())])
    );
    assert_eq!(w.entries.entered(w.ran, 5), None);
    assert_eq!(w.entries.entered(w.ana, 5), Some(true));
    assert_eq!(w.token_of(w.ran), "");
    assert_eq!(w.vault.get(&tcg_plus_account(w.ran)).unwrap(), "");
}

#[test]
fn test_saved_sessions_are_found_after_a_restart() {
    let w = Wired::new();
    w.keep(w.ana, "token-2", &ana_account());
    assert_eq!(
        w.fresh().accounts().unwrap(),
        BTreeMap::from([(w.ana, ana_account())])
    );
}

#[test]
fn test_a_damaged_account_entry_still_counts_as_signed_in() {
    let w = Wired::new();
    w.vault.set(&tcg_plus_token(w.ana), "token-2").unwrap();
    w.vault.set(&tcg_plus_account(w.ana), "{not json").unwrap();
    let expected = BTreeMap::from([(w.ana, TcgPlusAccount::named(""))]);
    assert_eq!(w.fresh().accounts().unwrap(), expected);
}

#[test]
fn test_an_account_entry_that_is_not_an_object_still_counts_as_signed_in() {
    let w = Wired::new();
    w.vault.set(&tcg_plus_token(w.ana), "token-2").unwrap();
    w.vault
        .set(&tcg_plus_account(w.ana), r#"["Ana", "bnid-2"]"#)
        .unwrap();
    let fresh = w.fresh();
    assert_eq!(
        fresh.account(w.ana).unwrap(),
        Some(TcgPlusAccount::named(""))
    );
    assert_eq!(fresh.account(w.ran).unwrap(), None);
}

#[test]
fn test_sessions_of_deleted_players_are_ignored() {
    let w = Wired::new();
    w.keep(999, "token-2", &ana_account());
    assert!(w.fresh().accounts().unwrap().is_empty());
}
