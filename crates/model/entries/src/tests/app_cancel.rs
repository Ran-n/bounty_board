/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/16 02:52:21.754215
+ Revised: 	2026/12/23 15:00:17.820790
*/

//! Withdrawing an entry, through TCG+'s API or on its own page in the TCG+ window, and naming the entry a time
//! clash is with.

use super::world::{Wired, call, ran_account};
use crate::ports::{Area, SignInWindowError};
use crate::{EntryError, EntryOutcome, EntryResult};
use bounty_board_core::failures::SourceError;
use bounty_board_core::log_capture::logs_at;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const URL: &str = "https://www.bandai-tcg-plus.com/event/5";

fn entries_of(account: &str, events: &[i64]) -> BTreeMap<String, BTreeSet<i64>> {
    BTreeMap::from([(account.to_owned(), events.iter().copied().collect())])
}

/// What the user does in the TCG+ window: cancel the entry there.
fn cancels_on_the_page(w: &Wired) {
    let api = Arc::clone(&w.api);
    w.window.with(|s| {
        s.on_visit = Some(Arc::new(move || {
            api.with(|s| s.entries.entry("bnid-1".to_owned()).or_default().remove(&5));
        }));
    });
}

#[test]
fn test_a_cancel_tcg_plus_has_no_entry_for_unmarks_it() {
    let w = Wired::signed_in();
    w.api.with(|s| s.entries = entries_of("bnid-1", &[5]));
    w.entries.refresh(None);
    w.api
        .with(|s| s.cancel_answer = EntryResult::new(EntryOutcome::NotEntered));
    assert_eq!(
        w.entries.cancel(w.ran, 5).unwrap().outcome,
        EntryOutcome::NotEntered
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(false));
}

#[test]
fn test_cancel_withdraws_and_unmarks() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    assert_eq!(
        w.entries.cancel(w.ran, 5).unwrap().outcome,
        EntryOutcome::Cancelled
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(false));
    assert_eq!(w.calls().last(), Some(&call("cancel", "Ran", 5)));
}

#[test]
fn test_a_refused_cancellation_keeps_the_entry() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    w.api
        .with(|s| s.cancel_answer = EntryResult::with_detail(EntryOutcome::Refused, "too late"));
    assert_eq!(
        w.entries.cancel(w.ran, 5).unwrap().outcome,
        EntryOutcome::Refused
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_a_cancellation_left_to_the_site_keeps_the_entry() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    w.api
        .with(|s| s.cancel_answer = EntryResult::new(EntryOutcome::CancelOnSite));
    assert_eq!(
        w.entries.cancel(w.ran, 5).unwrap().outcome,
        EntryOutcome::CancelOnSite
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_the_page_opens_signed_in_as_the_player_and_a_cancel_there_is_seen() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    cancels_on_the_page(&w);
    let over = Area::new(1, 2, 3, 4);
    let found = w.entries.cancel_on_site(w.ran, 5, URL, Some(over)).unwrap();
    assert_eq!(found, EntryResult::new(EntryOutcome::Cancelled));
    assert_eq!(
        w.window.with(|s| s.visits.clone()),
        [("token-1".to_owned(), URL.to_owned())]
    );
    assert_eq!(w.window.with(|s| s.opened.clone()), [Some(over)]);
    assert_eq!(w.entries.entered(w.ran, 5), Some(false));
}

#[test]
fn test_closing_the_page_without_cancelling_keeps_the_entry() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    let found = w.entries.cancel_on_site(w.ran, 5, URL, None).unwrap();
    assert_eq!(found.outcome, EntryOutcome::StillEntered);
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}

#[test]
fn test_a_session_the_site_renewed_is_kept() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    // the site renewed it, so the old one is gone
    w.api.with(|s| {
        s.accounts.insert("token-1b".to_owned(), ran_account());
        s.valid = BTreeSet::from(["token-1b".to_owned()]);
    });
    w.window.with(|s| s.held = Some("token-1b".to_owned()));
    let (found, logged) = logs_at(tracing::Level::TRACE, || {
        w.entries.cancel_on_site(w.ran, 5, URL, None).unwrap()
    });
    assert_eq!(found.outcome, EntryOutcome::StillEntered);
    assert_eq!(w.token_of(w.ran), "token-1b");
    assert!(!logged.contains("token-1b"), "{logged}");
}

/// Whatever account the window was left signed in to became the player's, and took their next entries.
#[test]
fn regression_another_account_signed_in_on_the_page_is_not_kept() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    w.api.with(|s| {
        let mut other = ran_account();
        other.account_id = "bnid-other".to_owned();
        s.accounts.insert("token-other".to_owned(), other);
        s.valid.insert("token-other".to_owned());
    });
    w.window.with(|s| s.held = Some("token-other".to_owned()));
    let found = w.entries.cancel_on_site(w.ran, 5, URL, None).unwrap();
    assert_eq!(found.outcome, EntryOutcome::StillEntered);
    assert_eq!(w.token_of(w.ran), "token-1");
}

#[test]
fn test_cancelling_on_the_page_needs_a_session() {
    let w = Wired::signed_in();
    assert!(super::world::signed_out(
        w.entries.cancel_on_site(w.ana, 5, URL, None)
    ));
    assert!(w.window.with(|s| s.visits.is_empty()));
}

#[test]
fn test_a_page_window_that_cannot_open_is_raised() {
    let w = Wired::signed_in();
    w.window
        .with(|s| s.error = Some(SignInWindowError("no WebView2".to_owned())));
    let found = w.entries.cancel_on_site(w.ran, 5, URL, None);
    assert!(matches!(found, Err(EntryError::Window(_))), "{found:?}");
}

#[test]
fn test_tcg_plus_down_after_the_page_is_raised_and_the_entry_kept() {
    let w = Wired::signed_in();
    w.entries.register(w.ran, 5, &[]).unwrap();
    let api = Arc::clone(&w.api);
    w.window.with(|s| {
        s.on_visit = Some(Arc::new(move || {
            api.with(|s| s.down = Some(SourceError::Unreachable("offline".to_owned())));
        }));
    });
    let found = w.entries.cancel_on_site(w.ran, 5, URL, None);
    assert!(
        matches!(&found, Err(EntryError::Source(e)) if e.to_string() == "offline"),
        "{found:?}"
    );
    assert_eq!(w.entries.entered(w.ran, 5), Some(true));
}
