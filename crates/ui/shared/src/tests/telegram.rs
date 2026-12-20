/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 02:48:14.811452
+ Revised: 	2026/12/20 13:05:19.268466
*/

//! Detecting a chat: Telegram is asked off the UI thread and the answer goes into the field, saved.

use super::{told, until, window};
use crate::{
    fields::{Outcome, SavingField},
    messages::Kind,
    telegram_chat::ChatDetector,
};
use bounty_board_alerts::NotifyError;
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use std::sync::mpsc;

/// An empty field whose saves answer `saving`.
fn field(saving: Outcome, cx: &mut VisualTestContext) -> Entity<SavingField> {
    let save = move |_: &str, _: &mut gpui::App| saving.clone();
    cx.update(|window, cx| cx.new(|cx| SavingField::with_value(("chat", ""), save, window, cx)))
}

/// The field's text, and the last message, once `find` answered; `saving` is how the field's save goes.
fn detected(
    cx: &mut TestAppContext,
    find: impl FnOnce() -> Result<String, NotifyError> + Send + 'static,
    saving: Outcome,
) -> (String, Option<(Kind, String)>) {
    let (_, cx) = window(cx);
    let field = field(saving, cx);
    detect(&field, find, cx);
    let text = field.read_with(cx, |field, cx| field.input().read(cx).text().to_owned());
    (text, told(cx).pop())
}

/// Detect the chat for `field`, until `find` has answered.
fn detect(
    field: &Entity<SavingField>,
    find: impl FnOnce() -> Result<String, NotifyError> + Send + 'static,
    cx: &mut VisualTestContext,
) {
    let (go, wait) = mpsc::channel::<()>();
    let detector = cx.new(|_| ChatDetector::default());
    let held = move || {
        wait.recv().expect("told to go on");
        find()
    };
    detector.update(cx, |detector, cx| detector.detect(held, field, cx));
    assert!(
        detector.read_with(cx, |detector, _| detector.is_asking()),
        "the button is dimmed meanwhile"
    );
    go.send(()).expect("the work waits");
    until(cx, "the answer", |cx| {
        !detector.read_with(cx, |detector, _| detector.is_asking())
    });
}

fn settle(field: &Entity<SavingField>, outcome: Outcome, cx: &mut VisualTestContext) {
    field.update(cx, |field, cx| field.settle(outcome, cx));
}

/// "Chat found and saved.", as a list of messages.
fn found_and_saved() -> Vec<(Kind, String)> {
    let words = bounty_board_i18n::t("settings.channels.chat_found");
    vec![(Kind::Done, words)]
}

/// A player's field saves to the database and the vault, which takes a while: the chat was said to be saved before it
/// was, and when it was then refused, the message and the error contradicted each other.
#[gpui::test]
fn regression_a_chat_is_said_to_be_saved_only_once_it_is(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let found = || Ok("4242".to_owned());
    let refused = field(Outcome::UnderWay, cx);
    detect(&refused, found, cx);
    assert_eq!(told(cx), [], "it is on its way");
    settle(&refused, Outcome::Refused("failure.vault".into()), cx);
    assert_eq!(told(cx), [], "the field says why");
    assert!(refused.read_with(cx, |field, _| field.error().is_some()));
    let saved = field(Outcome::UnderWay, cx);
    detect(&saved, found, cx);
    assert_eq!(told(cx), []);
    settle(&saved, Outcome::Saved, cx);
    assert_eq!(told(cx), found_and_saved());
}

/// The answer to what was typed before is none about the chat that waits behind it.
#[gpui::test]
fn regression_a_chat_found_during_another_save_waits_for_its_own(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let field = field(Outcome::UnderWay, cx);
    field.update(cx, |field, cx| field.fill("1", cx));
    detect(&field, || Ok("4242".to_owned()), cx);
    settle(&field, Outcome::Saved, cx);
    assert_eq!(told(cx), [], "that was the 1");
    settle(&field, Outcome::Saved, cx);
    assert_eq!(told(cx), found_and_saved());
}

#[gpui::test]
fn unit_a_chat_found_that_is_the_saved_one_is_said_at_once(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let field = field(Outcome::UnderWay, cx);
    field.update(cx, |field, cx| field.fill("4242", cx));
    settle(&field, Outcome::Saved, cx);
    detect(&field, || Ok("4242".to_owned()), cx);
    assert_eq!(told(cx), found_and_saved());
}

/// Typed over before its turn, the chat is never saved, and nothing says it was, then or later.
#[gpui::test]
fn unit_a_chat_typed_over_before_it_was_saved_is_not_said_to_be(cx: &mut TestAppContext) {
    let (_, cx) = window(cx);
    let field = field(Outcome::UnderWay, cx);
    for typed_over_with in ["7", "1"] {
        field.update(cx, |field, cx| field.fill("1", cx));
        detect(&field, || Ok("4242".to_owned()), cx);
        field.update(cx, |field, cx| field.fill(typed_over_with, cx));
        settle(&field, Outcome::Saved, cx);
        if typed_over_with == "7" {
            settle(&field, Outcome::Saved, cx);
        }
        field.update(cx, |field, cx| field.fill("4242", cx));
        settle(&field, Outcome::Saved, cx);
        assert_eq!(told(cx), [], "{typed_over_with}");
    }
}

#[gpui::test]
fn unit_the_chat_found_is_put_in_the_field_saved_and_said(cx: &mut TestAppContext) {
    let (text, message) = detected(cx, || Ok("4242".to_owned()), Outcome::Saved);
    let words = bounty_board_i18n::t("settings.channels.chat_found");
    assert_eq!(
        (text.as_str(), message),
        ("4242", Some((Kind::Done, words)))
    );
}

#[gpui::test]
fn unit_a_chat_that_cannot_be_saved_is_not_said_to_be_found(cx: &mut TestAppContext) {
    let refused = Outcome::Refused("failure.vault".into());
    let (text, message) = detected(cx, || Ok("4242".to_owned()), refused);
    assert_eq!(
        (text.as_str(), message),
        ("4242", None),
        "the field says why"
    );
}

#[gpui::test]
fn unit_no_message_a_refusal_and_a_bug_are_each_told(cx: &mut TestAppContext) {
    let (_, message) = detected(cx, || Ok(String::new()), Outcome::Saved);
    let none = bounty_board_i18n::t("settings.channels.no_messages");
    assert_eq!(message, Some((Kind::Failure, none)));
    let refused = || Err(NotifyError("timed out".to_owned()));
    let (text, message) = detected(cx, refused, Outcome::Saved);
    assert!(text.is_empty());
    assert!(message.is_some_and(|(_, words)| words.contains("timed out")));
    let (_, message) = detected(cx, || panic!("boom"), Outcome::Saved);
    let bug = bounty_board_i18n::t("failure.bug");
    assert_eq!(message, Some((Kind::Failure, bug)));
}
