/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.906080
+ Revised: 	2026/12/23 15:00:18.225386
*/

//! A player's TCG+ session: renewed once when TCG+ turns it down, forgotten when it can't be, read from the vault
//! once and kept consistent across threads.

use super::world::{Wired, ana_account, ran_account, signed_out};
use crate::EntryOutcome;
use crate::testing::GetHook;
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::SecretVault;
use bounty_board_settings::ports::tcg_plus_token;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Barrier, Mutex};
use std::time::Duration;

#[test]
fn test_signed_out_nothing_is_tried() {
    let w = Wired::new();
    assert!(signed_out(w.entries.register(w.ran, 5, &[])));
    assert!(w.calls().is_empty());
}

#[test]
fn test_a_turned_down_token_is_renewed_once_and_kept() {
    let w = Wired::signed_in();
    w.api.with(|s| {
        s.valid = BTreeSet::from(["token-2".to_owned()]);
        s.renewals = BTreeMap::from([("token-1".to_owned(), "token-1b".to_owned())]);
    });
    assert_eq!(
        w.entries.register(w.ran, 5, &[]).unwrap().outcome,
        EntryOutcome::Registered
    );
    assert_eq!(w.token_of(w.ran), "token-1b");
}

/// Each call renewed the old token itself; TCG+ renews a token once, so the second renewal was refused and signed
/// the player out while the first had just succeeded (a lookup and a chip click at the same time).
#[test]
fn regression_two_calls_turned_down_together_renew_the_session_once() {
    let w = Wired::signed_in();
    w.api.with(|s| {
        s.valid = BTreeSet::from(["token-2".to_owned()]);
        s.renewals = BTreeMap::from([("token-1".to_owned(), "token-1b".to_owned())]);
    });
    let both_refused = Arc::new(Barrier::new(2));
    // each call's first request: both are turned down before either renews
    *w.api.check_hook.lock().unwrap() = Some(Arc::new(move |token: &str| {
        if token == "token-1" {
            both_refused.wait();
        }
    }));
    let calls: Vec<_> = [5, 6]
        .into_iter()
        .map(|event| {
            let entries = Arc::clone(&w.entries);
            let ran = w.ran;
            std::thread::spawn(move || entries.register(ran, event, &[]).unwrap().outcome)
        })
        .collect();
    let outcomes: Vec<EntryOutcome> = calls.into_iter().map(|c| c.join().unwrap()).collect();
    assert_eq!(outcomes, [EntryOutcome::Registered; 2]);
    assert_eq!(
        w.entries.accounts().unwrap(),
        BTreeMap::from([(w.ran, ran_account())])
    );
    assert_eq!(w.token_of(w.ran), "token-1b");
}

/// The accounts were read outside the lock: a sign-out meanwhile found nothing to drop yet, and the player then
/// showed as signed in until the app restarted.
#[test]
fn regression_a_sign_out_while_the_accounts_are_first_read_stays_done() {
    let w = Wired::signed_in();
    let signing_out: Arc<Mutex<Option<std::thread::JoinHandle<()>>>> = Arc::default();
    let (entries, started, ran) = (Arc::clone(&w.entries), Arc::clone(&signing_out), w.ran);
    let hook: GetHook = Arc::new(move |name, vault| {
        // read while still signed in
        let value = vault.get(name);
        let mut started = started.lock().unwrap();
        if started.is_none() {
            let entries = Arc::clone(&entries);
            let thread = std::thread::spawn(move || entries.forget(ran).unwrap());
            // it waits for the read to finish, then drops the player
            std::thread::sleep(Duration::from_millis(200));
            *started = Some(thread);
        }
        Some(value)
    });
    w.vault.hook(Some(hook));
    w.entries.accounts().unwrap();
    let thread = signing_out.lock().unwrap().take().unwrap();
    thread.join().unwrap();
    w.vault.hook(None);
    assert!(w.entries.accounts().unwrap().is_empty());
    assert_eq!(w.token_of(w.ran), "");
}

#[test]
fn test_a_session_that_cant_be_renewed_signs_that_player_out() {
    let w = Wired::signed_in();
    w.keep(w.ana, "token-2", &ana_account());
    w.api
        .with(|s| s.valid = BTreeSet::from(["token-2".to_owned()]));
    assert!(signed_out(w.entries.register(w.ran, 5, &[])));
    assert_eq!(
        w.entries.accounts().unwrap(),
        BTreeMap::from([(w.ana, ana_account())])
    );
    assert!(w.calls().is_empty());
}

#[test]
fn test_a_renewed_token_turned_down_again_signs_out() {
    let w = Wired::signed_in();
    w.api.with(|s| {
        s.valid = BTreeSet::new();
        s.renewals = BTreeMap::from([("token-1".to_owned(), "token-1b".to_owned())]);
        s.reject_renewed = true;
    });
    assert!(signed_out(w.entries.register(w.ran, 5, &[])));
    assert!(w.entries.accounts().unwrap().is_empty());
}

#[test]
fn test_the_accounts_are_read_from_storage_once() {
    let w = Wired::signed_in();
    w.entries.accounts().unwrap();
    let begun = w.uow.begun();
    assert_eq!(
        w.entries.accounts().unwrap(),
        BTreeMap::from([(w.ran, ran_account())])
    );
    // players read again otherwise
    assert_eq!(w.uow.begun(), begun);
}

/// Between the first look and the lock, another thread may have read them already: that read stands.
#[test]
fn test_accounts_another_thread_loaded_first_are_kept() {
    let w = Wired::signed_in();
    let (entries, ana) = (Arc::clone(&w.entries), w.ana);
    w.uow.on_begin(Some(Arc::new(move || {
        entries.state().accounts = Some(BTreeMap::from([(ana, ana_account())]));
    })));
    let found = w.entries.accounts().unwrap();
    w.uow.on_begin(None);
    assert_eq!(found, BTreeMap::from([(w.ana, ana_account())]));
}

#[test]
fn test_tokens_never_reach_the_log() {
    let w = Wired::new();
    let (_, logged) = logs_at(tracing::Level::TRACE, || {
        w.entries.sign_in_with_token(w.ran, "token-1").unwrap();
        w.entries.register(w.ran, 5, &[]).unwrap();
    });
    assert!(!logged.contains("token-1"), "{logged}");
}

#[test]
fn test_entered_waits_for_the_lock_the_other_readers_take() {
    let w = Wired::signed_in();
    // the entries' own lock; `state` is the sessions', which no drawing may wait for
    let held = w.entries.known_entries();
    let (entries, ran) = (Arc::clone(&w.entries), w.ran);
    let (done, seen) = (Arc::new(Mutex::new(false)), Arc::new(Mutex::new(false)));
    let flag = Arc::clone(&done);
    let reader = std::thread::spawn(move || {
        entries.entered(ran, 5);
        *flag.lock().unwrap() = true;
    });
    std::thread::sleep(Duration::from_millis(300));
    *seen.lock().unwrap() = *done.lock().unwrap();
    drop(held);
    reader.join().unwrap();
    assert!(!*seen.lock().unwrap());
    assert!(*done.lock().unwrap());
}

#[test]
fn test_warm_up_renews_a_refused_session_once() {
    let w = Wired::signed_in();
    let opens: jiff::Timestamp = "2026-11-22T09:00:00Z".parse().unwrap();
    w.api.with(|s| {
        s.valid.remove("token-1");
        s.renewals
            .insert("token-1".to_owned(), "token-1b".to_owned());
        s.conditions_for
            .insert(5, crate::EntryConditions::opening(opens));
    });
    let conditions = w.entries.warm_up(w.ran, 5).unwrap();
    assert_eq!(conditions.opens_at, Some(opens));
    assert_eq!(w.vault.get(&tcg_plus_token(w.ran)).unwrap(), "token-1b");
    assert_eq!(
        w.api.with(|s| s.prepared),
        1,
        "the entry itself is one call"
    );
}

#[test]
fn test_warm_up_of_a_player_not_signed_in_says_so() {
    let w = Wired::new();
    assert!(signed_out(w.entries.warm_up(w.ana, 5)));
}
