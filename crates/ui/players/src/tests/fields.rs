/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.843061
+ Revised: 	2026/12/20 17:14:08.285844
*/

//! What is typed and picked in a card's fields, until it is stored or turned down.

use super::{
    desk::{BUG, Desk},
    guarded::Trouble,
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_players::PlayerError;
use bounty_board_ui_shared::{fields::InputEvent, tab::Tab};
use gpui::TestAppContext;
use serde_json::json;

#[gpui::test]
fn test_saved_country_shows_its_flag(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("country", "Portugal")], cx);
    assert_eq!(desk.card(id)["country"], "PT", "whose flag is drawn");
    assert_eq!(desk.field(id, "country")["text"], "Portugal");
}

#[gpui::test]
fn test_unknown_country_cannot_be_saved(cx: &mut TestAppContext) {
    let (desk, id) = Desk::with_one(&[], cx);
    let refused = desk.world.data.model.set_field(id, "country", "Narnia");
    assert!(matches!(refused, Err(PlayerError::Invalid(_))));
    assert_eq!(desk.world.stored(id).country, "");
}

#[gpui::test]
fn unit_a_date_of_birth_that_is_none_is_refused_under_the_field(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    desk.leave((id, "birth_date"), "the 23rd");
    assert!(desk.field(id, "birth_date")["error"].is_string());
    assert_eq!(desk.world.stored(id).birth_date, "");
    assert_eq!(desk.world.data.called("set_field"), 0);
}

#[gpui::test]
fn test_a_phone_country_the_player_cannot_have_shows_the_refusal_and_keeps_the_old_code(
    cx: &mut TestAppContext,
) {
    let (mut desk, id) = Desk::with_one(&[("phone_country", "ES")], cx);
    desk.done(|tab, cx| tab.pick_phone_country(id, "ZZ", cx));
    let card = desk.card(id);
    assert!(card["phone_country_problem"].is_string());
    assert_eq!([&card["phone_country"], &card["dial_code"]], ["ES", "+34"]);
    assert_eq!(desk.world.stored(id).phone_country, "ES");
    let written = desk.world.data.called("set_field");
    assert_eq!(written, 0, "checked before it is written");
    desk.done(|tab, cx| tab.pick_phone_country(id, "PT", cx));
    let problem = desk.card(id)["phone_country_problem"].take();
    assert!(problem.is_null(), "it was mended");
}

/// The newest pick waits for the one being stored, and is the one that stays.
#[gpui::test]
fn unit_the_last_country_picked_is_the_one_stored(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    desk.world.data.hold("set_field");
    for code in ["PT", "FR", "CA"] {
        desk.act(|tab, cx| tab.pick_phone_country(id, code, cx));
        assert_eq!(desk.card(id)["phone_country"], code, "shown at once");
    }
    desk.world.data.let_go("set_field");
    desk.rest();
    assert_eq!(desk.world.stored(id).phone_country, "CA");
    assert_eq!(desk.card(id)["dial_code"], "+1");
    let written = desk.world.data.called("set_field");
    assert_eq!(written, 2, "FR was never the last");
}

#[gpui::test]
fn unit_a_phone_country_that_cannot_be_stored_says_why_and_goes_back(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("phone_country", "ES")], cx);
    desk.world.data.fail("set_field", Some(Trouble::Database));
    desk.done(|tab, cx| tab.pick_phone_country(id, "PT", cx));
    let card = desk.card(id);
    assert_eq!(card["phone_country"], "ES");
    assert_eq!(card["phone_country_problem"], BUG);
}

/// The box kept the country that was not stored, its flag beside the phone's that had gone back.
#[gpui::test]
fn regression_a_country_that_cannot_be_stored_says_why_and_goes_back(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("country", "Spain")], cx);
    desk.world.data.fail("set_field", Some(Trouble::Database));
    desk.leave((id, "country"), "Portugal");
    let field = desk.field(id, "country");
    assert_eq!([&field["text"], &field["error"]], ["Spain", BUG]);
    assert_eq!(desk.card(id)["country"], "ES", "whose flag is drawn");
    desk.world.data.fail("set_field", None);
    desk.leave((id, "country"), "Portugal");
    desk.until("Portugal", |desk| {
        desk.field(id, "country")["saved"] == true
    });
    assert_eq!(desk.world.stored(id).country, "Portugal");
    assert_eq!(desk.card(id)["country"], "PT");
}

/// What is typed stays in the field, with the reason under it, and can be saved again unchanged.
#[gpui::test]
fn unit_a_field_that_cannot_be_stored_keeps_what_was_typed_and_says_why(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    desk.world.data.fail("set_field", Some(Trouble::Bug));
    desk.leave((id, "first_name"), "Ana");
    let field = desk.field(id, "first_name");
    assert_eq!([&field["text"], &field["error"]], ["Ana", BUG]);
    assert_eq!(desk.card(id)["title"], "Unnamed player");
    desk.world.data.fail("set_field", None);
    desk.leave((id, "first_name"), "Ana");
    desk.until("the name", |desk| desk.card(id)["title"] == "Ana");
    assert_eq!(desk.told(), [], "the field says it all");
}

#[gpui::test]
fn unit_a_field_is_stored_without_the_spaces_around_it(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    desk.leave((id, "username"), "  ana_l ");
    assert_eq!(desk.field(id, "username")["text"], "ana_l");
    assert_eq!(desk.world.stored(id).username, "ana_l");
}

/// A field is left while a read asked for before is still on its way: that read has the name there was.
#[gpui::test]
fn regression_an_older_read_does_not_undo_what_was_just_stored(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("first_name", "Ana")], cx);
    // The players are read first and the accounts after, so this read has the old name already.
    desk.world.data.hold("accounts");
    desk.act(Tab::refresh);
    desk.until("the read", |desk| desk.world.data.called("accounts") == 2);
    desk.leave((id, "first_name"), "Bea");
    desk.world.data.let_go("accounts");
    desk.rest();
    assert_eq!(desk.card(id)["title"], "Bea");
    assert_eq!(desk.field(id, "first_name")["text"], "Bea");
}

#[gpui::test]
fn unit_a_field_stored_after_its_player_was_deleted_is_nobodys(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    let input = desk.input(id, "first_name");
    desk.world.data.hold("set_field");
    desk.type_in(&input, "Ana", InputEvent::Left);
    desk.until("the save", |desk| desk.world.data.called("set_field") == 1);
    desk.world.data.model.delete_player(id).expect("deleted");
    desk.refresh();
    desk.world.data.let_go("set_field");
    desk.until("its end", |desk| {
        desk.tab.read_with(desk.cx, |tab, _| tab.stored == 1)
    });
    assert_eq!(desk.said()["cards"], json!([]));
}

/// A player's data is theirs: nothing of it is in the log, whatever goes well or wrong.
#[gpui::test]
fn unit_nothing_personal_is_logged(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    let typed = [
        ("first_name", "Wendeline"),
        ("email", "wendeline@secret.test"),
        ("phone", "611223344"),
        ("birth_date", "1987-06-05"),
        ("bandai_id", "998877"),
    ];
    let ((), log) = logs_at(tracing::Level::TRACE, || {
        for (name, value) in typed {
            desk.leave((id, name), value);
        }
        desk.leave((id, "email"), "wendeline.at.secret");
        desk.act(|tab, cx| tab.send_test(id, cx));
        desk.world.data.fail("set_field", Some(Trouble::Database));
        desk.leave((id, "last_name"), "Quillfeather");
        desk.act(|tab, cx| tab.ask_to_delete(Some(id), cx));
        desk.done(|tab, cx| tab.delete(id, cx));
    });
    assert!(log.contains("last_name"), "which field it was: {log}");
    let secrets = typed.map(|(_, value)| value).into_iter();
    for secret in secrets.chain(["wendeline.at", "Quillfeather"]) {
        assert!(!log.contains(secret), "{secret} is in the log: {log}");
    }
}
