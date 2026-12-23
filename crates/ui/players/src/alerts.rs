/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:34.373217
+ Revised: 	2026/12/23 15:00:27.973746
*/

//! Where a player gets the alerts about their own events: the email and Telegram switches, the chat found on Telegram,
//! and the test alert.

use crate::{
    card::{CHAT, Test},
    failure::{Failure, words},
    tab::PlayersTab,
};
use bounty_board_alerts::{
    DispatchResult,
    delivery_words::{PlayerNames, player_names, test_result},
};
use bounty_board_i18n::t;
use bounty_board_players::Player;
use bounty_board_settings::Switch;
use bounty_board_ui_shared::{
    background::{self, Failures, Job, JobError},
    messages,
};
use gpui::Context;
use std::sync::Arc;

const SWITCH_THREAD: &str = "bounty-board-player-switch";
const TEST_THREAD: &str = "bounty-board-player-test";

impl PlayersTab {
    /// Turn the switch called `name` (`email_alerts`, `telegram_alerts`): its field shows or hides at once, and it is
    /// dimmed until it is stored.
    pub(crate) fn switch(
        &mut self,
        (id, name): (i64, &'static str),
        to: Switch,
        cx: &mut Context<Self>,
    ) {
        let Some(card) = self.card_mut(id) else {
            return;
        };
        card.alerts.switching.insert(name, to == Switch::On);
        let data = Arc::clone(&self.services.data);
        let job = Job::new(SWITCH_THREAD).label(format!("switching {name} of player {id}"));
        let job = job
            .gate(&self.writes)
            .failures(Failures::Bugs)
            .awaited_at_quit();
        let work = move || data.set_switch(id, name, to).map_err(Failure::from);
        background::run(job, cx, work, move |tab, saved, cx| {
            tab.switched((id, name), saved, cx);
        });
        cx.notify();
    }

    /// It is stored, or it goes back to what it was and the reason is told.
    fn switched(
        &mut self,
        (id, name): (i64, &'static str),
        saved: Result<Player, JobError<Failure>>,
        cx: &mut Context<Self>,
    ) {
        self.stored_something();
        cx.notify();
        if let Err(error) = &saved {
            messages::error(words(error), cx);
        }
        let Some(card) = self.card_mut(id) else {
            return;
        };
        card.alerts.switching.remove(name);
        if let Ok(player) = saved {
            card.player.adopt(&player, name);
            card.alerts.forget_problem(); // it was about the channels as they were
        }
    }

    /// Ask Telegram for the last chat with the app's bot, for this player's field.
    pub(crate) fn detect_chat(&self, id: i64, cx: &mut Context<Self>) {
        let Some(card) = self.card(id) else {
            return;
        };
        let Some(field) = card.field(CHAT) else {
            return;
        };
        let data = Arc::clone(&self.services.data);
        card.alerts.detector.update(cx, |detector, cx| {
            detector.detect(move || data.find_telegram_chat(), field, cx);
        });
    }

    /// Send a test alert to the player's own addresses.
    pub(crate) fn send_test(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(card) = self.card_mut(id) else {
            return;
        };
        if matches!(card.alerts.test, Test::Sending) {
            return;
        }
        card.alerts.test = Test::Sending;
        let data = Arc::clone(&self.services.data);
        let job = Job::new(TEST_THREAD).failures(Failures::Bugs);
        let work = move || {
            let result = data.send_player_test(id)?;
            Ok::<_, Failure>((result, player_names(&data.players()?)))
        };
        background::run(job, cx, work, move |tab, sent, cx| tab.sent(id, sent, cx));
        cx.notify();
    }

    /// It arrived, which is a message, or it didn't, which the card says beside the button: the words name the player,
    /// and a failure told as a message is written in the log.
    fn sent(
        &mut self,
        id: i64,
        sent: Result<(DispatchResult, PlayerNames), JobError<Failure>>,
        cx: &mut Context<Self>,
    ) {
        let test = match sent {
            Err(error) => Test::Failed(error),
            Ok((result, names)) => match test_result(&result, &t("players.test_nowhere"), &names) {
                Ok(told) => {
                    messages::show(told, cx);
                    Test::Quiet
                }
                Err(_) => Test::NotSent(result, names),
            },
        };
        if let Some(card) = self.card_mut(id) {
            card.alerts.test = test;
        }
        cx.notify();
    }
}
