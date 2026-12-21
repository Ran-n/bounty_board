/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.492181
+ Revised: 	2026/12/20 17:14:08.131453
*/

//! Signing in with a token copied from the TCG+ site by hand: the field under the card's header.

use crate::{
    TARGET,
    card::{Account, Token, part},
    failure::foreseen,
    tab::PlayersTab,
};
use bounty_board_entries::{EntryError, TcgPlusAccount};
use bounty_board_ui_shared::{
    background::{self, Job, JobError},
    fields::{InputEvent, TextInput},
};
use gpui::{AppContext, Context, Entity, Window};
use std::sync::Arc;

const TOKEN_THREAD: &str = "bounty-board-sign-in-token";

impl Account {
    /// The token field, when it is the one whose text is in `input`.
    fn token_in(&mut self, input: &Entity<TextInput>) -> Option<&mut Token> {
        self.token.as_mut().filter(|token| token.input == *input)
    }
}

impl PlayersTab {
    /// Open the token field of the player's card, empty, or close it.
    pub(crate) fn toggle_token(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.card_mut(id) else {
            return;
        };
        cx.notify();
        if card.account.token.take().is_some() {
            return;
        }
        let input = cx.new(|cx| TextInput::new(part(id, "token"), "", window, cx).masked());
        cx.subscribe(&input, move |tab, input, event, cx| {
            if *event != InputEvent::Changed {
                tab.send_token(id, &input, cx);
            }
        })
        .detach();
        card.account.token = Some(Token {
            input,
            asked: String::new(),
            checking: false,
            problem: None,
        });
    }

    /// Have TCG+ check the token typed in `input`. Enter says so, and then leaving the field says it again: a token is
    /// sent once, and one that was turned down only after it was changed.
    fn send_token(&mut self, id: i64, input: &Entity<TextInput>, cx: &mut Context<Self>) {
        if self.is_going(id) {
            tracing::info!(target: TARGET, "no token is sent for player {id}, who is being deleted");
            return;
        }
        let Some(card) = self.card_mut(id) else {
            return;
        };
        let Some(token) = card.account.token_in(input) else {
            return;
        };
        let typed = input.read(cx).text().to_owned();
        if typed.trim().is_empty() || token.checking || typed == token.asked {
            return;
        }
        token.asked.clone_from(&typed);
        (token.checking, token.problem) = (true, None);
        card.account.problem = None; // why the window failed: this is the next try
        input.update(cx, |input, cx| input.set_availability(false, cx));
        let data = Arc::clone(&self.services.data);
        let input = input.clone();
        let work = move || foreseen("a TCG+ token", data.sign_in_with_token(id, &typed));
        background::run(Job::new(TOKEN_THREAD), cx, work, move |tab, checked, cx| {
            tab.token_checked((id, &input), checked, cx);
        });
        cx.notify();
    }

    fn token_checked(
        &mut self,
        (id, input): (i64, &Entity<TextInput>),
        checked: Result<TcgPlusAccount, JobError<EntryError>>,
        cx: &mut Context<Self>,
    ) {
        input.update(cx, |input, cx| input.set_availability(true, cx));
        cx.notify();
        let error = match checked {
            Ok(account) => return self.signed_in(id, account, cx),
            Err(error) => error,
        };
        let card = self.card_mut(id);
        let Some(token) = card.and_then(|card| card.account.token_in(input)) else {
            tracing::info!(target: TARGET, "the token field of player {id} was closed before TCG+ answered");
            return;
        };
        token.checking = false;
        let turned_down = matches!(&error, JobError::Expected(error)
            if error.is_signed_out() || matches!(error, EntryError::AccountTaken(_)));
        if !turned_down {
            token.asked.clear(); // offline, the vault: the same token can be tried again
        }
        // Signed out to be deleted, and still there because that failed: TCG+ said nothing against the token.
        let overtaken = matches!(
            &error,
            JobError::Expected(EntryError::SignedOutMeanwhile(_))
        );
        token.problem = (!overtaken).then_some(error);
    }
}
