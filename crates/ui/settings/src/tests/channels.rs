/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:58:43.950445
+ Revised: 	2026/12/20 17:09:10.170142
*/

//! The channels: the switches, and the chat found by Telegram (`test_settings_sections.py`,
//! `test_background_work.py`).

use super::{
    made_up::{Answers, World, locked},
    shown::{Shown, act, show},
};
use crate::sections::channels::Channel;
use bounty_board_alerts::NotifyError;
use bounty_board_ui_shared::{fields::SavingField, messages::Kind};
use gpui::{Entity, TestAppContext};

const BUG: &str = "Something went wrong inside the app. The details are in the log.";

fn chat(shown: &mut Shown) -> Entity<SavingField> {
    act!(shown, channels, |channels, _cx| channels
        .chat()
        .field()
        .clone())
}

fn finds(shown: &Shown, chat: Result<&str, NotifyError>) {
    *locked(&shown.world.model.chat) = chat.map(str::to_owned);
}

/// Press Detect, and what is said once Telegram answered.
fn detect(shown: &mut Shown) -> (Kind, String) {
    act!(shown, channels, |channels, cx| channels.detect(cx));
    shown.message()
}

#[gpui::test]
fn unit_each_channel_has_its_switch(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    for channel in [Channel::Toast, Channel::Email, Channel::Telegram] {
        act!(shown, channels, |channels, cx| channels
            .switch(channel, &true, cx));
    }
    let current = shown.world.current();
    let on = (
        current.toast_enabled,
        current.email.enabled,
        current.telegram.enabled,
    );
    assert_eq!(on, (true, true, true));
}

#[gpui::test]
fn test_detecting_the_chat_fills_and_saves_it(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    finds(&shown, Ok("4242"));
    let said = detect(&mut shown);
    assert_eq!(said, (Kind::Done, "Chat found and saved.".to_owned()));
    assert_eq!(shown.told()["channels"]["chat"], "4242");
    assert_eq!(shown.world.current().telegram.chat_id, "4242");
}

#[gpui::test]
fn test_detecting_with_no_messages_says_what_to_do(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    finds(&shown, Ok(""));
    let (_, said) = detect(&mut shown);
    let what_to_do = "No messages found. Send your bot any message, then try again.";
    assert_eq!(said, what_to_do);
    assert_eq!(shown.world.current().telegram.chat_id, "");
}

#[gpui::test]
fn test_detecting_with_telegram_down_says_why(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let refused = "Telegram doesn't accept the bot token: check it in Settings → Telegram.";
    finds(&shown, Err(NotifyError(refused.to_owned())));
    let (kind, said) = detect(&mut shown);
    assert_eq!(said, format!("Couldn't find the chat: {refused}"));
    assert_eq!(kind, Kind::Failure);
}

#[gpui::test]
fn test_detecting_the_chat_asks_telegram_off_the_ui_with_the_button_dimmed(
    cx: &mut TestAppContext,
) {
    let mut shown = show(World::new(), cx);
    finds(&shown, Ok("4242"));
    shown.world.model.answer(Answers::Held);
    act!(shown, channels, |channels, cx| channels.detect(cx));
    let channels = shown.told()["channels"].clone();
    assert_eq!(channels["detecting"], true);
    assert_ne!(channels["chat"], "4242");
    shown.world.model.answer(Answers::AtOnce);
    let told = shown.until("the chat", |told| told["channels"]["detecting"] == false);
    assert_eq!(told["channels"]["chat"], "4242");
    let asked = shown.world.model.runs_of("bounty-board-telegram-detect");
    assert_eq!(asked, 1);
}

/// The tab was opened again before Telegram answered: the field was replaced, and the chat found went nowhere, unsaid.
#[gpui::test]
fn regression_a_chat_found_after_the_tab_was_opened_again_is_filled_in_and_saved(
    cx: &mut TestAppContext,
) {
    let mut shown = show(World::new(), cx);
    finds(&shown, Ok("4242"));
    shown.world.model.answer(Answers::Held);
    act!(shown, channels, |channels, cx| channels.detect(cx));
    shown.again();
    assert_eq!(shown.told()["channels"]["detecting"], true);
    shown.world.model.answer(Answers::AtOnce);
    let said = shown.message();
    assert_eq!(said, (Kind::Done, "Chat found and saved.".to_owned()));
    assert_eq!(shown.told()["channels"]["chat"], "4242");
    assert_eq!(shown.world.current().telegram.chat_id, "4242");
    let field = chat(&mut shown);
    shown.type_in(&field, "77"); // the field on screen is the one that saves
    assert_eq!(shown.world.current().telegram.chat_id, "77");
    shown.again();
    assert_eq!(shown.told()["channels"]["chat"], "77");
}

#[gpui::test]
fn test_detecting_the_chat_with_a_bug_says_so_and_undims_the_button(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.model.answer(Answers::Panic);
    assert_eq!(detect(&mut shown).1, BUG);
    assert_eq!(shown.told()["channels"]["detecting"], false);
}

#[gpui::test]
fn test_a_typed_chat_id_is_saved_trimmed(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let field = chat(&mut shown);
    shown.type_in(&field, " 77 ");
    assert_eq!(shown.world.current().telegram.chat_id, "77");
}
