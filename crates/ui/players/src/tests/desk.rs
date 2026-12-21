/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.767481
+ Revised: 	2026/12/20 15:43:36.223938
*/

//! The tab in a window of gpui's own making, and what a test does to it and reads off it.

use super::world::World;
use crate::{
    PlayersTab,
    card::{Card, Test},
};
use bounty_board_settings::Switch;
use bounty_board_ui_shared::{
    driver::Inspect,
    fields::{InputEvent, TextInput},
    messages::{Kind, messages},
    tab::Tab,
};
use gpui::{App, Context, Entity, TestAppContext, VisualTestContext};
use serde_json::Value;
use std::time::{Duration, Instant};

/// What a bug, or a database that fails, is said to be.
pub const BUG: &str = "Something went wrong inside the app. The details are in the log.";

pub struct Desk<'a> {
    pub world: World,
    pub tab: Entity<PlayersTab>,
    pub cx: &'a mut VisualTestContext,
}

/// Whether nothing is under way on `card`, but for a field being saved.
fn rests(card: &Card, cx: &App) -> bool {
    let token = card.account.token.as_ref();
    let busy = card.account.signing_out
        || token.is_some_and(|token| token.checking)
        || card.phone_country.saving
        || card.alerts.detector.read(cx).is_asking()
        || matches!(card.alerts.test, Test::Sending);
    !busy && card.alerts.switching.is_empty()
}

impl<'a> Desk<'a> {
    /// The tab on `world`, its players read, in English.
    pub fn open(world: World, cx: &'a mut TestAppContext) -> Self {
        bounty_board_i18n::choose("en");
        let services = world.services();
        let (tab, cx) = cx.add_window_view(|window, cx| PlayersTab::new(services, window, cx));
        let mut desk = Self { world, tab, cx };
        desk.refresh();
        desk
    }

    /// The tab with one player, whose `fields` are these.
    pub fn with_one(fields: &[(&str, &str)], cx: &'a mut TestAppContext) -> (Self, i64) {
        let world = World::new();
        let id = world.player(fields);
        (Self::open(world, cx), id)
    }

    /// What `act` does on the tab; what it started is still under way.
    pub fn act<R>(
        &mut self,
        act: impl FnOnce(&mut PlayersTab, &mut Context<PlayersTab>) -> R,
    ) -> R {
        let tab = self.tab.clone();
        tab.update(self.cx, act)
    }

    /// [`act`](Self::act), and wait until all of it is done and shown.
    pub fn done<R>(
        &mut self,
        act: impl FnOnce(&mut PlayersTab, &mut Context<PlayersTab>) -> R,
    ) -> R {
        let result = self.act(act);
        self.rest();
        result
    }

    /// Read the players again, as the shell has the tab do when it is shown.
    pub fn refresh(&mut self) {
        self.done(Tab::refresh);
    }

    /// Runs what waits on the UI thread until `reached`: gpui's test application doesn't wait for other threads.
    pub fn until(&mut self, what: &str, mut reached: impl FnMut(&mut Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            self.cx.run_until_parked();
            if reached(self) {
                return;
            }
            assert!(Instant::now() < deadline, "{what} never came");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Until nothing is under way; a field being saved is [`Self::leave`]'s to wait for.
    pub fn rest(&mut self) {
        self.until("rest", |desk| {
            desk.tab.read_with(desk.cx, |tab, cx| {
                let busy = tab.loader.busy()
                    || tab.adding
                    || tab.sign_in.closing
                    || tab.sign_in.waiting.is_some()
                    || tab.asked.is_some_and(|asked| asked.deleting)
                    || !tab.rules_busy.is_empty();
                !busy && tab.cards.iter().all(|card| rests(card, cx))
            })
        });
    }

    /// What the tab says of itself.
    pub fn said(&mut self) -> Value {
        let tab = self.tab.clone();
        self.cx
            .update(|window, cx| tab.read(cx).inspect(window, cx))
    }

    /// What the card of the player `id` says of itself.
    pub fn card(&mut self, id: i64) -> Value {
        let mut said = self.said();
        let cards = said["cards"].as_array_mut().expect("the cards");
        let card = cards.iter_mut().find(|card| card["id"] == id);
        card.unwrap_or_else(|| panic!("no card of player {id}"))
            .take()
    }

    /// The TCG+ account on the card of `id`; its `state` is `signed-out`, `signed-in`, `waiting`, `asking` or
    /// `deleting`.
    pub fn account(&mut self, id: i64) -> Value {
        self.card(id)["account"].take()
    }

    /// The messages on screen, the newest last.
    pub fn told(&mut self) -> Vec<(Kind, String)> {
        self.cx.run_until_parked();
        self.cx.update(|_, cx| {
            let messages = messages(cx).read(cx);
            let texts = messages.texts().into_iter();
            texts.map(|(kind, text)| (kind, text.to_owned())).collect()
        })
    }

    /// The last message's words.
    pub fn last_told(&mut self) -> String {
        self.told().pop().expect("a message").1
    }

    /// Put `text` in `input` as typing does, then tell that `event` came.
    pub fn type_in(&mut self, input: &Entity<TextInput>, text: &str, event: InputEvent) {
        input.update(self.cx, |input, cx| {
            input.set_text(text, cx);
            cx.emit(InputEvent::Changed);
            cx.emit(event);
        });
        self.cx.run_until_parked();
    }

    /// Type `text` in the field called `name` of the player `id` and leave it, until it is stored or turned down.
    pub fn leave(&mut self, (id, name): (i64, &str), text: &str) {
        let input = self.input(id, name);
        self.type_in(&input, text, InputEvent::Left);
        self.until("the field saved or refused", |desk| {
            let field = desk.field(id, name);
            field["saved"] == true || !field["error"].is_null()
        });
    }

    /// What the field called `name` on the card of `id` shows; null for an alert's field that is not there.
    pub fn field(&mut self, id: i64, name: &str) -> Value {
        let mut card = self.card(id);
        let channels = &mut card["alerts"]["channels"];
        match name {
            "alert_email" => channels["email_alerts"]["field"].take(),
            "telegram_chat_id" => channels["telegram_alerts"]["field"].take(),
            _ => card["fields"][name].take(),
        }
    }

    /// The text field called `name` on the card of `id`.
    pub fn input(&mut self, id: i64, name: &str) -> Entity<TextInput> {
        self.tab.read_with(self.cx, |tab, cx| {
            let card = tab.card(id).expect("the card");
            card.field(name)
                .expect("the field")
                .read(cx)
                .input()
                .clone()
        })
    }

    /// Open the token field of the player's card, or close it.
    pub fn toggle_token(&mut self, id: i64) {
        let tab = self.tab.clone();
        self.cx
            .update(|window, cx| tab.update(cx, |tab, cx| tab.toggle_token(id, window, cx)));
        self.cx.run_until_parked();
    }

    /// The text field for a token, which is open on the card of `id`.
    pub fn token(&mut self, id: i64) -> Entity<TextInput> {
        self.tab.read_with(self.cx, |tab, _| {
            let account = &tab.card(id).expect("the card").account;
            account.token.as_ref().expect("an open field").input.clone()
        })
    }

    /// Turn the switch called `name` of the player `id`, until it is stored.
    pub fn flip(&mut self, id: i64, name: &'static str, to: Switch) {
        self.done(|tab, cx| tab.switch((id, name), to, cx));
    }
}

/// `text` as a message of something done.
pub fn good(text: &str) -> (Kind, String) {
    (Kind::Done, text.to_owned())
}

/// `text` as a message of a failure.
pub fn bad(text: &str) -> (Kind, String) {
    (Kind::Failure, text.to_owned())
}
