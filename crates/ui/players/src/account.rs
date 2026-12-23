/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.309270
+ Revised: 	2026/12/23 15:00:27.740728
*/

//! Signing a player in to TCG+ and out of it. "Sign in to TCG+" opens TCG+'s own page in a window over the app; once the
//! player has signed in there its session is kept and the window closes. A token copied from the TCG+ site by hand is
//! the way round it (`token`). Sessions go to the system's credential store, never to a file.

use crate::{
    TARGET,
    card::Account,
    failure::{Failure, foreseen, sign_out_words},
    tab::PlayersTab,
};
use bounty_board_entries::{Area, EntryError, TcgPlusAccount};
use bounty_board_i18n::{t, t_with};
use bounty_board_ui_shared::{
    background::{self, Failures, Job, JobError},
    messages,
    tab::Tab,
};
use gpui::Context;
use std::{convert::Infallible, sync::Arc};

const WINDOW_THREAD: &str = "bounty-board-sign-in-window";
const CLOSE_THREAD: &str = "bounty-board-sign-in-close";
const SIGN_OUT_THREAD: &str = "bounty-board-sign-out";

/// Who is signed in, in words; TCG+ doesn't always give a name.
pub(crate) fn signed_in_text(account: &TcgPlusAccount) -> String {
    match account.player_name.as_str() {
        "" => t("players.tcg_plus.signed_in_unnamed"),
        name => t_with("players.tcg_plus.signed_in", &[("name", &name)]),
    }
}

impl PlayersTab {
    /// Open the sign-in window for the player, over `over`; one is open at a time.
    pub(crate) fn open_sign_in(&mut self, id: i64, over: Option<Area>, cx: &mut Context<Self>) {
        if self.sign_in.waiting.is_some() || self.is_going(id) {
            return;
        }
        let Some(card) = self.card_mut(id) else {
            return;
        };
        (card.account.token, card.account.problem) = (None, None);
        self.sign_in.waiting = Some(id);
        let data = Arc::clone(&self.services.data);
        let job = Job::new(WINDOW_THREAD).label(format!("TCG+ sign-in of player {id}"));
        let work = move || foreseen("TCG+ sign-in", data.sign_in_with_window(id, over));
        background::run(job, cx, work, move |tab, ended, cx| {
            tab.sign_in.waiting = None;
            match ended {
                Ok(Some(account)) => tab.signed_in(id, account, cx),
                // Closed first, or the player was signed out to be deleted.
                Ok(None) | Err(JobError::Expected(EntryError::SignedOutMeanwhile(_))) => {}
                Err(error) => {
                    if let Some(card) = tab.card_mut(id) {
                        card.account.problem = Some(error);
                    }
                }
            }
            cx.notify();
        });
        cx.notify();
    }

    pub(crate) fn signed_in(&mut self, id: i64, account: TcgPlusAccount, cx: &mut Context<Self>) {
        self.stored_something();
        if self.is_going(id) {
            return self.forget_late_session(id, cx);
        }
        let Some(card) = self.card_mut(id) else {
            return self.forget_late_session(id, cx);
        };
        card.account = Account::default();
        let player = card.player.handle();
        let who = signed_in_text(&account);
        let values: [(&str, &dyn std::fmt::Display); 2] = [("player", &player), ("account", &who)];
        messages::show(t_with("players.tcg_plus.done", &values), cx);
        self.accounts.insert(id, account);
        self.refresh(cx);
        cx.notify();
    }

    /// A sign-in that began only after the sign-out of a player being deleted ended well all the same: its session must
    /// not outlive them either.
    fn forget_late_session(&mut self, id: i64, cx: &mut Context<Self>) {
        tracing::info!(target: TARGET, "player {id} signed in while being deleted; signing them out");
        let data = Arc::clone(&self.services.data);
        let work =
            move || foreseen("a late TCG+ sign-out", data.sign_out(id)).map_err(Failure::from);
        background::run(
            Job::new(SIGN_OUT_THREAD).awaited_at_quit(),
            cx,
            work,
            |tab, done, cx| {
                tab.stored_something();
                if let Err(error) = done {
                    messages::error(sign_out_words(&error), cx);
                }
                tab.refresh(cx);
            },
        );
    }

    /// Close the sign-in window: its process may take a moment to end. The sign-in then ends by itself.
    pub(crate) fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.sign_in.closing, true) {
            return;
        }
        let data = Arc::clone(&self.services.data);
        let work = move || {
            data.close_sign_in_window();
            Ok::<(), Infallible>(())
        };
        let job = Job::new(CLOSE_THREAD).failures(Failures::Bugs);
        background::run(job, cx, work, |tab, closed, cx| {
            tab.sign_in.closing = false;
            if let Err(error) = closed {
                messages::error(error.text(|never| match *never {}), cx);
            }
            cx.notify();
        });
        cx.notify();
    }

    /// Forget the player's TCG+ session.
    pub(crate) fn sign_out(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(card) = self.card_mut(id) else {
            return;
        };
        if std::mem::replace(&mut card.account.signing_out, true) {
            return;
        }
        let data = Arc::clone(&self.services.data);
        let work = move || foreseen("a TCG+ sign-out", data.sign_out(id)).map_err(Failure::from);
        background::run(
            Job::new(SIGN_OUT_THREAD).awaited_at_quit(),
            cx,
            work,
            move |tab, done, cx| {
                tab.stored_something();
                if let Some(card) = tab.card_mut(id) {
                    card.account.signing_out = false;
                }
                match done {
                    Ok(()) => drop(tab.accounts.remove(&id)),
                    Err(error) => messages::error(sign_out_words(&error), cx),
                }
                tab.refresh(cx);
                cx.notify();
            },
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::signed_in_text;
    use bounty_board_entries::TcgPlusAccount;

    #[test]
    fn test_a_signed_in_account_is_named_when_tcg_plus_gives_a_name_and_not_otherwise() {
        bounty_board_i18n::choose("en");
        let said = |name: &str| signed_in_text(&TcgPlusAccount::new(name, "bnid-9"));
        assert_eq!(said("Ana Pérez"), "Signed in as Ana Pérez");
        assert_eq!(said(""), "Signed in");
    }
}
