/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:13.808964
+ Revised: 	2026/12/20 15:29:13.808964
*/

//! Who is signed in, as the cards ask for it.

use super::world::{Wired, ana_account};
use crate::EntryError;
use bounty_board_core::log_capture::logs_at;
use bounty_board_core::store::StoreError;
use bounty_board_settings::SecretVaultError;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// Far more than an answer needs on a busy machine.
const LONG: Duration = Duration::from_secs(20);

#[test]
fn unit_the_signed_in_players_are_the_saved_ones_with_a_session() {
    let wired = Wired::new();
    let found = wired.entries.signed_in_players().expect("readable");
    assert!(found.players.is_empty() && found.vault_error.is_none());
    wired.keep(wired.ana, "token-2", &ana_account());
    let found = wired.fresh().signed_in_players().expect("readable");
    let ids: Vec<_> = found.players.iter().map(|player| player.id).collect();
    assert_eq!(ids, [Some(wired.ana)]);
}

#[test]
fn unit_a_locked_vault_signs_nobody_in_and_says_so() {
    let wired = Wired::signed_in();
    wired.vault.hook(Some(Arc::new(|_, _| {
        Some(Err(SecretVaultError("locked".to_owned())))
    })));
    let (found, log) = logs_at(tracing::Level::ERROR, || wired.entries.signed_in_players());
    let found = found.expect("told apart from a bug");
    assert!(found.players.is_empty() && found.vault_error.is_some());
    assert!(log.contains("TCG+ sessions unreadable"), "{log}");
}

#[test]
fn unit_players_that_cannot_be_read_are_an_error() {
    let wired = Wired::signed_in();
    let broken = StoreError::Failed("disk".to_owned());
    wired.uow.fail_with(Some(broken));
    let found = wired.entries.signed_in_players();
    assert!(matches!(found, Err(EntryError::Store(_))));
}

/// The window reads who is entered as it draws: it waited for the credential store while the sessions were read.
#[test]
fn regression_who_is_entered_is_answered_while_the_vault_is_read() {
    let wired = Wired::signed_in();
    let (reached, reading) = mpsc::channel();
    let (go, held) = mpsc::channel::<()>();
    let (reached, held) = (Mutex::new(reached), Mutex::new(held));
    wired.vault.hook(Some(Arc::new(move |_, _| {
        // the test may have what it came for already
        reached.lock().expect("unbroken").send(()).ok();
        // until the test lets go of it
        held.lock().expect("unbroken").recv().ok();
        None
    })));
    let entries = Arc::clone(&wired.entries);
    let sessions = std::thread::spawn(move || entries.accounts().map(|accounts| accounts.len()));
    reading.recv_timeout(LONG).expect("the vault is being read");
    let (entries, ran) = (Arc::clone(&wired.entries), wired.ran);
    let (done, answer) = mpsc::channel();
    let asking = std::thread::spawn(move || done.send(entries.entered(ran, 1)));
    let answer = answer.recv_timeout(LONG);
    drop(go);
    assert_eq!(answer, Ok(None), "not read yet, said at once");
    asking.join().expect("ended").expect("heard");
    assert_eq!(sessions.join().expect("ended").expect("read"), 1);
}
