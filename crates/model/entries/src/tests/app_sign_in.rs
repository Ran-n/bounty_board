/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.930210
+ Revised: 	2026/12/20 17:27:34.692598
*/

//! Signing each saved player in to their own TCG+ account (from the sign-in window or a pasted session token),
//! keeping the sessions apart, and finding them again after a restart.

use super::world::{Wired, ana_account, ran_account, signed_out};
use crate::ports::{Area, SignInWindowError};
use crate::{EntryError, TcgPlusAccount};
use bounty_board_core::failures::SourceError;
use bounty_board_core::stop::StopSignal;
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::{tcg_plus_account, tcg_plus_token};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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

/// Ran is signed out, as deleting a player does, whenever TCG+ is asked about `token`, before it answers.
fn sign_out_while_asked(w: &Wired, token: &'static str) {
    let (entries, ran) = (Arc::clone(&w.entries), w.ran);
    *w.api.check_hook.lock().unwrap() = Some(Arc::new(move |asked: &str| {
        if asked == token {
            entries.sign_out(ran).unwrap();
        }
    }));
}

fn nothing_kept(w: &Wired) -> bool {
    w.vault.values().values().all(String::is_empty) && w.entries.accounts().unwrap().is_empty()
}

/// The session came back once TCG+ answered: a deleted player's token stayed in the vault, and their account was
/// refused to every other player until the app restarted.
#[test]
fn regression_a_sign_out_while_a_token_is_checked_keeps_nothing_of_it() {
    for through_the_window in [false, true] {
        let w = Wired::new();
        sign_out_while_asked(&w, "token-1");
        let found = if through_the_window {
            w.entries.sign_in_with_window(w.ran, None).map(drop)
        } else {
            w.entries.sign_in_with_token(w.ran, "token-1").map(drop)
        };
        let overtaken = matches!(found, Err(EntryError::SignedOutMeanwhile(id)) if id == w.ran);
        assert!(overtaken, "{found:?}");
        assert!(nothing_kept(&w));
        *w.api.check_hook.lock().unwrap() = None;
        let account = w.entries.sign_in_with_token(w.ana, "token-1");
        assert_eq!(account.unwrap(), ran_account(), "it is free again");
    }
}

/// The window is open while the player is deleted, and hands its token over all the same.
#[test]
fn regression_a_sign_out_while_the_window_is_open_keeps_nothing_of_it() {
    let w = Wired::new();
    let open = StopSignal::new();
    w.window.with(|s| s.hold = Some(open.clone()));
    let (entries, ran) = (Arc::clone(&w.entries), w.ran);
    let signing_in = std::thread::spawn(move || entries.sign_in_with_window(ran, None));
    while w.window.with(|s| s.opened.is_empty()) {
        std::thread::yield_now();
    }
    w.entries.sign_out(w.ran).unwrap();
    open.set();
    let found = signing_in.join().unwrap();
    let overtaken = matches!(found, Err(EntryError::SignedOutMeanwhile(_)));
    assert!(overtaken, "{found:?}");
    assert!(nothing_kept(&w));
}

/// The renewed token was written back for a player signed out while TCG+ was renewing it.
#[test]
fn regression_a_sign_out_while_the_session_is_renewed_stays_done() {
    let w = Wired::signed_in();
    w.api.with(|s| {
        s.valid.clear();
        s.renewals = BTreeMap::from([("token-1".to_owned(), "token-1b".to_owned())]);
    });
    sign_out_while_asked(&w, "token-1");
    assert!(signed_out(w.entries.register(w.ran, 5, &[])));
    assert!(nothing_kept(&w));
    assert!(w.calls().is_empty());
}

/// What the TCG+ window renewed while the player was signed out is not kept either.
#[test]
fn regression_a_sign_out_while_the_event_page_is_open_stays_done() {
    let w = Wired::signed_in();
    let (entries, ran) = (Arc::clone(&w.entries), w.ran);
    w.window.with(|s| {
        s.held = Some("token-1b".to_owned());
        s.on_visit = Some(Arc::new(move || entries.sign_out(ran).unwrap()));
    });
    let found = w
        .entries
        .cancel_on_site(w.ran, 5, "https://tcg.test/5", None);
    assert!(signed_out(found));
    assert!(nothing_kept(&w));
}

/// The entries TCG+ told of a player signed out meanwhile counted as theirs until the app restarted.
#[test]
fn regression_the_entries_of_a_player_signed_out_meanwhile_are_not_known() {
    let w = Wired::signed_in();
    let entered = BTreeSet::from([5]);
    w.api
        .with(|s| s.entries = BTreeMap::from([("bnid-1".to_owned(), entered)]));
    sign_out_while_asked(&w, "token-1");
    w.entries.refresh(None);
    assert!(!w.entries.entered_by_anyone(5));
    w.keep(w.ran, "token-1", &ran_account());
    w.entries.fire(w.ran, 6).unwrap();
    assert_eq!(w.calls().len(), 1, "it was sent before the sign-out");
    assert!(!w.entries.entered_by_anyone(6));
    assert!(nothing_kept(&w));
}

/// A session that expired under a call is not the one of a sign-in since.
#[test]
fn regression_an_expired_session_does_not_take_a_newer_one_with_it() {
    let w = Wired::signed_in();
    w.api.with(|s| s.valid.remove("token-1"));
    let (entries, ran) = (Arc::clone(&w.entries), w.ran);
    *w.api.check_hook.lock().unwrap() = Some(Arc::new(move |asked: &str| {
        if asked == "token-1" {
            entries.sign_out(ran).unwrap();
            entries.sign_in_with_token(ran, "token-2").unwrap();
        }
    }));
    w.entries.warm_up(w.ran, 5).unwrap();
    assert_eq!(w.token_of(w.ran), "token-2");
    let expected = BTreeMap::from([(w.ran, ana_account())]);
    assert_eq!(w.entries.accounts().unwrap(), expected);
}

#[test]
fn unit_a_player_signed_out_can_sign_in_again() {
    let w = Wired::new();
    w.entries.sign_out(w.ran).unwrap();
    let account = w.entries.sign_in_with_token(w.ran, "token-1");
    assert_eq!(account.unwrap(), ran_account());
    assert_eq!(w.token_of(w.ran), "token-1");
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
