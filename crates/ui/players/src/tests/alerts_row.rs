/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.226708
+ Revised: 	2026/12/20 15:43:36.010859
*/

//! Where a player's own alerts go: the switches, the address and the chat beside them, and the test.

use super::{
    desk::{BUG, Desk, bad, good},
    guarded::Trouble,
};
use crate::PlayersTab;
use bounty_board_settings::{SettingsRepository, Switch};
use bounty_board_ui_shared::tab::Tab;
use gpui::{Context, TestAppContext};
use serde_json::{Value, json};

const NO_ADDRESS: &str = "Email is on but has no address: nothing is sent";
const NO_CHAT: &str = "Telegram is on but has no chat ID: nothing is sent";
const DIGITS_ONLY: &str = "A chat ID is digits only (a group's starts with -)";
const FOUND: &str = "Chat found and saved.";

/// Whether each channel's field is there: the email's and Telegram's.
fn open(desk: &mut Desk<'_>, id: i64) -> [bool; 2] {
    ["alert_email", "telegram_chat_id"].map(|name| !desk.field(id, name).is_null())
}

/// Whether the test is offered, sent right now, and what went wrong with the last one.
fn test(desk: &mut Desk<'_>, id: i64) -> Value {
    let alerts = desk.card(id)["alerts"].take();
    json!([
        alerts["offers_test"],
        alerts["testing"],
        alerts["test_problem"]
    ])
}

/// Where the player `id` gets their alerts, as stored: each channel with its address.
fn contacts(desk: &Desk<'_>, id: i64) -> Value {
    let contacts = desk.world.stored(id).contacts();
    let contacts = contacts.iter();
    contacts
        .map(|contact| json!([contact.channel, contact.address]))
        .collect()
}

#[gpui::test]
fn test_alert_fields_show_only_while_their_switch_is_on(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    assert_eq!(open(&mut desk, id), [false, false]);
    desk.flip(id, "telegram_alerts", Switch::On);
    assert_eq!(open(&mut desk, id), [false, true]);
    assert!(desk.world.stored(id).telegram_alerts);
    desk.flip(id, "email_alerts", Switch::On);
    desk.flip(id, "telegram_alerts", Switch::Off);
    assert_eq!(open(&mut desk, id), [true, false]);
}

#[gpui::test]
fn test_alert_email_starts_as_the_players_email_and_follows_it(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("email", "ana@x.test")], cx);
    desk.flip(id, "email_alerts", Switch::On);
    assert_eq!(desk.field(id, "alert_email")["text"], "ana@x.test");
    desk.leave((id, "email"), "ana@y.test");
    assert_eq!(desk.field(id, "alert_email")["text"], "ana@y.test");
    assert_eq!(contacts(&desk, id), json!([["email", "ana@y.test"]]));
    desk.leave((id, "alert_email"), "parent@x.test");
    desk.leave((id, "email"), "ana@z.test");
    let address = desk.field(id, "alert_email");
    assert_eq!(address["text"], "parent@x.test", "another one stays put");
    assert_eq!(contacts(&desk, id), json!([["email", "parent@x.test"]]));
    desk.leave((id, "alert_email"), "ANA@Z.test");
    let stored = desk.world.stored(id).alert_email;
    assert_eq!(stored, "", "their Email again: it follows it from now on");
    assert_eq!(desk.field(id, "alert_email")["text"], "ana@z.test");
}

#[gpui::test]
fn test_send_test_shows_while_a_channel_is_on_and_names_what_is_missing(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    let footer = |desk: &mut Desk<'_>| {
        let alerts = desk.card(id)["alerts"].take();
        json!([alerts["offers_test"], alerts["missing"]])
    };
    assert_eq!(footer(&mut desk), json!([false, null]));
    for name in ["email_alerts", "telegram_alerts"] {
        desk.flip(id, name, Switch::On);
    }
    let both = format!("{NO_ADDRESS} · {NO_CHAT}");
    assert_eq!(footer(&mut desk), json!([true, both]));
    desk.leave((id, "telegram_chat_id"), "77");
    assert_eq!(footer(&mut desk), json!([true, NO_ADDRESS]));
    desk.leave((id, "email"), "ana@x.test");
    assert_eq!(footer(&mut desk), json!([true, null]), "Send test alone");
}

#[gpui::test]
fn test_send_test_reports_how_it_went(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("email", "ana@x.test")], cx);
    desk.flip(id, "telegram_alerts", Switch::On);
    desk.done(|tab, cx| tab.send_test(id, cx));
    let nowhere = "Nothing to send to: switch on email or Telegram and fill in where.";
    assert_eq!(test(&mut desk, id), json!([true, false, nowhere]));
    desk.flip(id, "email_alerts", Switch::On);
    let mended = json!([true, false, null]);
    assert_eq!(test(&mut desk, id), mended, "that was before");
    desk.done(|tab, cx| tab.send_test(id, cx));
    assert!(desk.last_told().starts_with("Test sent on: Email → "));
    assert_eq!(test(&mut desk, id), mended);
}

/// The address is mended: what the test before it met is no news any more.
#[gpui::test]
fn unit_a_tests_problem_goes_once_the_address_is_another(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    desk.flip(id, "email_alerts", Switch::On);
    desk.done(|tab, cx| tab.send_test(id, cx));
    assert!(test(&mut desk, id)[2].is_string());
    desk.leave((id, "alert_email"), "ana@x.test");
    assert_eq!(test(&mut desk, id)[2], Value::Null);
}

#[gpui::test]
fn test_telegram_chat_id_is_checked_and_detected_from_the_last_message(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    desk.flip(id, "telegram_alerts", Switch::On);
    desk.leave((id, "telegram_chat_id"), "@ana");
    assert_eq!(desk.field(id, "telegram_chat_id")["error"], DIGITS_ONLY);
    desk.act(|tab, cx| tab.detect_chat(id, cx)); // the fake bot's last message came from chat 5
    desk.until("the chat saved", |desk| !desk.told().is_empty());
    let field = desk.field(id, "telegram_chat_id");
    assert_eq!(json!([field["text"], field["error"]]), json!(["5", null]));
    assert_eq!(contacts(&desk, id), json!([["telegram", "5"]]));
    let yours = desk.world.settings.current().telegram.chat_id.clone();
    assert_eq!(yours, "", "yours stays as it was");
    assert_eq!(desk.told(), [good(FOUND)]);
}

#[gpui::test]
fn test_a_detected_chat_id_the_player_card_refuses_is_not_announced_as_found(
    cx: &mut TestAppContext,
) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    desk.flip(id, "telegram_alerts", Switch::On);
    let detect = |tab: &mut PlayersTab, cx: &mut Context<PlayersTab>| {
        let card = tab.card(id).expect("the card");
        let field = card.field("telegram_chat_id").expect("its field").clone();
        card.alerts.detector.update(cx, |detector, cx| {
            detector.detect(|| Ok("@ana".to_owned()), &field, cx);
        });
    };
    desk.done(detect);
    assert_eq!(desk.field(id, "telegram_chat_id")["error"], DIGITS_ONLY);
    assert_eq!(desk.told(), []);
    assert_eq!(contacts(&desk, id), json!([]));
}

#[gpui::test]
fn test_a_players_test_is_sent_off_the_ui_with_the_button_dimmed(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("email", "ana@x.test")], cx);
    desk.flip(id, "email_alerts", Switch::On);
    desk.world.data.hold("send_player_test");
    desk.act(|tab, cx| {
        tab.send_test(id, cx);
        tab.send_test(id, cx);
    });
    let sent = |desk: &Desk<'_>| desk.world.data.called("send_player_test");
    desk.until("the sending", |desk| sent(desk) == 1);
    assert_eq!(test(&mut desk, id), json!([true, true, null]));
    assert_eq!(desk.told(), []);
    desk.world.data.let_go("send_player_test");
    desk.rest();
    assert_eq!(test(&mut desk, id), json!([true, false, null]));
    assert!(desk.last_told().starts_with("Test sent on: Email"));
    assert_eq!(sent(&desk), 1, "pressed twice, sent once");
}

#[gpui::test]
fn test_a_players_test_that_fails_unexpectedly_says_so_and_undims_the_button(
    cx: &mut TestAppContext,
) {
    let (mut desk, id) = Desk::with_one(&[("email", "ana@x.test")], cx);
    desk.flip(id, "email_alerts", Switch::On);
    for trouble in [Trouble::Bug, Trouble::Database] {
        desk.world.data.fail("send_player_test", Some(trouble));
        desk.done(|tab, cx| tab.send_test(id, cx));
        assert_eq!(test(&mut desk, id), json!([true, false, BUG]));
    }
}

#[gpui::test]
fn test_a_chat_detected_for_a_player_lands_in_the_card_on_screen(cx: &mut TestAppContext) {
    let (mut desk, ana) = Desk::with_one(&[], cx);
    desk.world.data.hold("find_telegram_chat");
    desk.act(|tab, cx| tab.detect_chat(ana, cx));
    assert_eq!(desk.card(ana)["alerts"]["detecting"], true);
    // The card is drawn again, and its player read again, while Telegram answers.
    desk.act(|tab, cx| tab.ask_to_delete(Some(ana), cx));
    desk.act(|tab, cx| tab.ask_to_delete(None, cx));
    desk.act(Tab::refresh);
    desk.world.data.let_go("find_telegram_chat");
    desk.until("the chat saved", |desk| !desk.told().is_empty());
    let input = desk.input(ana, "telegram_chat_id");
    let shown = input.read_with(desk.cx, |input, _| input.text().to_owned());
    assert_eq!(shown, "5");
    assert_eq!(desk.world.stored(ana).telegram_chat_id, "5");
    assert_eq!(desk.told(), [good(FOUND)]);
}

#[gpui::test]
fn test_a_chat_detected_for_a_player_deleted_meanwhile_is_not_announced(cx: &mut TestAppContext) {
    let (mut desk, ana) = Desk::with_one(&[], cx);
    let detector = desk.act(|tab, _| tab.card(ana).expect("the card").alerts.detector.clone());
    desk.world.data.hold("find_telegram_chat");
    desk.act(|tab, cx| tab.detect_chat(ana, cx));
    desk.until("the question", |desk| {
        desk.world.data.called("find_telegram_chat") == 1
    });
    desk.world.data.model.delete_player(ana).expect("deleted");
    desk.refresh();
    desk.world.data.let_go("find_telegram_chat");
    desk.until("the answer", |desk| {
        !detector.read_with(desk.cx, |detector, _| detector.is_asking())
    });
    assert_eq!(desk.told(), []);
    assert_eq!(desk.world.players(), []);
    assert_eq!(desk.world.data.called("set_field"), 0);
}

#[gpui::test]
fn unit_a_switch_that_cannot_be_stored_goes_back_and_says_why(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    let shown = |desk: &mut Desk<'_>| {
        let channel = desk.card(id)["alerts"]["channels"]["email_alerts"].take();
        json!([channel["on"], channel["saving"]])
    };
    desk.world.data.fail("set_switch", Some(Trouble::Database));
    desk.act(|tab, cx| tab.switch((id, "email_alerts"), Switch::On, cx));
    assert_eq!(shown(&mut desk), json!([true, true]), "dimmed meanwhile");
    desk.rest();
    assert_eq!(shown(&mut desk), json!([false, false]));
    assert_eq!(desk.told(), [bad(BUG)]);
}
