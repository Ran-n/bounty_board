/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:14.607367
+ Revised: 	2026/12/20 21:34:53.388981
*/

//! The fields of the password and the token, which the credential store keeps (`test_settings_sections.py`).

use super::{
    made_up::{Answers, World, locked},
    shown::{Shown, act, open, show},
};
use crate::Secret;
use bounty_board_core::log_capture::logs_at;
use bounty_board_ui_shared::fields::SavingField;
use gpui::{Entity, TestAppContext};
use serde_json::Value;
use tracing::Level;

const BUG: &str = "Something went wrong inside the app. The details are in the log.";

fn secret(shown: &mut Shown, which: Secret) -> Entity<SavingField> {
    act!(shown, channels, |channels, cx| channels
        .secrets()
        .read(cx)
        .field(which)
        .clone())
}

/// The password's and the token's, as the tab tells of them.
fn secrets(told: &Value) -> [Value; 2] {
    [0, 1].map(|at| told["channels"]["secrets"][at].clone())
}

fn saving_ends(shown: &mut Shown) -> [Value; 2] {
    let told = shown.until("saved", |told| {
        secrets(told).iter().all(|secret| secret["saving"] == false)
    });
    secrets(&told)
}

#[gpui::test]
fn test_secret_fields_show_the_saved_secret_masked_and_save_a_new_one(cx: &mut TestAppContext) {
    let world = World::new();
    world.model.hold(Secret::TelegramToken, "123:abc");
    let mut shown = show(world, cx);
    let [password, token] = secrets(&shown.told());
    assert_eq!(token["shown"], "•••••••");
    assert_eq!(token["help"], "Saved in Windows Credential Manager");
    assert_eq!(password["shown"], "");
    assert_eq!(password["hint"], "Not saved yet");
    assert_eq!(password["help"], Value::Null);
    let field = secret(&mut shown, Secret::TelegramToken);
    assert_eq!(shown.text_of(&field), "123:abc");
    shown.type_in(&field, "123:abc"); // unchanged: nothing written back
    let saves = |shown: &Shown| shown.world.model.runs_of("bounty-board-save-secret");
    assert_eq!(saves(&shown), 0);
    let field = secret(&mut shown, Secret::SmtpPassword);
    shown.type_in(&field, " secret ");
    let [password, _] = saving_ends(&mut shown);
    assert_eq!(shown.world.model.held(Secret::SmtpPassword), "secret");
    assert_eq!((&password["error"], saves(&shown)), (&Value::Null, 1));
    assert_eq!(password["saved"], true);
}

#[gpui::test]
fn test_secret_fields_when_credential_manager_fails(cx: &mut TestAppContext) {
    let world = World::new();
    *locked(&world.model.vault_locked) = true;
    let mut shown = show(world, cx);
    let unreadable =
        "Windows Credential Manager can't be read right now. The details are in the log.";
    assert_eq!(secrets(&shown.told())[1]["help"], unreadable);
    let field = secret(&mut shown, Secret::TelegramToken);
    let ([_, token], log) = logs_at(Level::ERROR, || {
        shown.type_in(&field, "123:abc");
        saving_ends(&mut shown)
    });
    let unsaved = "Couldn't save it in Windows Credential Manager. The details are in the log.";
    assert_eq!(token["error"], unsaved);
    assert!(log.contains("saving a secret failed: "), "{log}");
}

/// What was read while a new secret was on its way is older than it: it must not come back over it.
#[gpui::test]
fn unit_a_secret_read_before_a_save_never_replaces_the_new_one(cx: &mut TestAppContext) {
    let world = World::new();
    world.model.hold(Secret::TelegramToken, "old");
    world.model.answer(Answers::Held);
    let mut shown = open(world, cx);
    let field = secret(&mut shown, Secret::TelegramToken);
    shown.type_in(&field, "new");
    shown.world.model.answer(Answers::AtOnce);
    saving_ends(&mut shown);
    let [_, token] = secrets(&shown.read());
    assert_eq!(
        (&token["shown"], &token["saved"]),
        (&"•••".into(), &true.into())
    );
    shown.again();
    let told = shown.read();
    assert_eq!(told["channels"]["secrets"][1]["shown"], "•••");
    let field = secret(&mut shown, Secret::TelegramToken);
    assert_eq!(shown.text_of(&field), "new");
    assert_eq!(shown.world.model.held(Secret::TelegramToken), "new");
}

/// One read asks for both secrets: the password saved while it ran leaves the token to be told when it ends.
#[gpui::test]
fn regression_the_other_secret_is_still_shown_when_one_is_saved_before_the_read_ends(
    cx: &mut TestAppContext,
) {
    let world = World::new();
    world.model.hold(Secret::TelegramToken, "123:abc");
    world.model.token_read.shut();
    let mut shown = open(world, cx);
    let model = shown.world.model.clone();
    shown.until("asked", |_| model.token_read.waiting() == 1);
    let field = secret(&mut shown, Secret::SmtpPassword);
    shown.type_in(&field, "secret");
    let [password, token] = saving_ends(&mut shown);
    assert_eq!(
        (&password["saved"], &token["read"]),
        (&true.into(), &false.into())
    );
    model.token_read.open();
    let [password, token] = secrets(&shown.read());
    assert_eq!(token["shown"], "•••••••");
    assert_eq!(token["help"], "Saved in Windows Credential Manager");
    assert_eq!(token["hint"], "Not saved yet"); // of a field emptied by hand
    assert_eq!(password["shown"], "••••••");
    assert_eq!(model.held(Secret::SmtpPassword), "secret");
}

/// The same when the token couldn't be read: it says so, and the log why.
#[gpui::test]
fn regression_the_other_secret_is_said_to_be_unreadable_when_one_is_saved_before_the_read_ends(
    cx: &mut TestAppContext,
) {
    let world = World::new();
    *locked(&world.model.vault_locked) = true;
    world.model.token_read.shut();
    let mut shown = open(world, cx);
    let model = shown.world.model.clone();
    shown.until("asked", |_| model.token_read.waiting() == 1);
    *locked(&model.vault_locked) = false; // unlocked again before the password is typed
    let field = secret(&mut shown, Secret::SmtpPassword);
    shown.type_in(&field, "secret");
    assert_eq!(saving_ends(&mut shown)[0]["saved"], true);
    let ([password, token], log) = logs_at(Level::ERROR, || {
        model.token_read.open();
        secrets(&shown.read())
    });
    let said = token["help"].as_str().unwrap_or_default();
    assert!(
        said.starts_with("Windows Credential Manager can't be read"),
        "{said}"
    );
    assert_eq!(
        (&password["error"], &password["shown"]),
        (&Value::Null, &"••••••".into())
    );
    assert!(log.contains("reading a saved secret failed: "), "{log}");
}

/// A save that failed leaves what was kept before it, which is read again when it isn't known yet.
#[gpui::test]
fn regression_a_secret_whose_save_failed_before_it_was_read_is_read_again(cx: &mut TestAppContext) {
    let world = World::new();
    world.model.hold(Secret::TelegramToken, "old");
    world.model.answer(Answers::Held);
    *locked(&world.model.vault_read_only) = true;
    let mut shown = open(world, cx);
    let field = secret(&mut shown, Secret::TelegramToken);
    shown.type_in(&field, "new");
    shown.world.model.answer(Answers::AtOnce);
    let [_, token] = secrets(&shown.read());
    assert_eq!(token["saving"], false);
    assert_eq!(shown.text_of(&field), "new");
    assert!(shown.error_of(&field).is_some());
    shown.again();
    let field = secret(&mut shown, Secret::TelegramToken);
    assert_eq!(shown.text_of(&field), "old");
}

/// A read asked for while a secret was on its way may bring the one before it, and come after it was kept.
#[gpui::test]
fn regression_a_secret_read_during_its_save_never_replaces_the_new_one(cx: &mut TestAppContext) {
    let world = World::new();
    world.model.hold(Secret::TelegramToken, "old");
    let mut shown = show(world, cx);
    let model = shown.world.model.clone();
    model.hold(Secret::SmtpPassword, "secret"); // seen on screen once the read is told
    model.saving.shut();
    model.token_read.shut();
    let field = secret(&mut shown, Secret::TelegramToken);
    shown.type_in(&field, "new");
    shown.again();
    shown.until("read", |_| model.token_read.waiting() == 1);
    model.saving.open();
    assert_eq!(saving_ends(&mut shown)[1]["saved"], true);
    model.token_read.open();
    shown.until("told", |told| secrets(told)[0]["shown"] == "••••••");
    assert_eq!(shown.text_of(&field), "new");
}

/// Opening the tab again while a secret is on its way keeps its field, which hears how it went.
#[gpui::test]
fn unit_a_secret_on_its_way_is_still_told_after_the_tab_was_opened_again(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.model.answer(Answers::Held);
    let field = secret(&mut shown, Secret::SmtpPassword);
    shown.type_in(&field, "secret");
    shown.again();
    assert_eq!(secrets(&shown.told())[0]["saving"], true);
    shown.world.model.answer(Answers::AtOnce);
    assert_eq!(saving_ends(&mut shown)[0]["saved"], true);
}

/// A refused value stays on screen until the tab is opened again, which shows what is saved.
#[gpui::test]
fn unit_opening_the_tab_again_forgets_a_refused_secret(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.model.answer(Answers::Panic);
    let field = secret(&mut shown, Secret::SmtpPassword);
    shown.type_in(&field, "secret");
    assert_eq!(saving_ends(&mut shown)[0]["error"], BUG);
    shown.world.model.answer(Answers::AtOnce);
    shown.again();
    let [password, _] = secrets(&shown.read());
    assert_eq!(
        (&password["shown"], &password["error"]),
        (&"".into(), &Value::Null)
    );
}
