/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:35.289970
+ Revised: 	2026/12/21 00:28:46.506715
*/

//! The cards: who is on them, and adding one.

use super::{
    desk::{BUG, Desk, bad},
    guarded::Trouble,
    world::World,
};
use gpui::TestAppContext;
use serde_json::{Value, json};

/// What a card's header says of who the player is.
fn header(card: &Value) -> Value {
    json!([card["initials"], card["title"], card["subline"]])
}

#[gpui::test]
fn test_only_one_card_confirms_at_a_time(cx: &mut TestAppContext) {
    let world = World::new();
    let [ana, bo] = ["Ana", "Bo"].map(|name| world.player(&[("first_name", name)]));
    let mut desk = Desk::open(world, cx);
    desk.act(|tab, cx| tab.ask_to_delete(Some(ana), cx));
    assert_eq!(desk.account(ana)["question"], "Delete Ana?");
    desk.act(|tab, cx| tab.ask_to_delete(Some(bo), cx));
    assert_eq!(desk.account(bo)["question"], "Delete Bo?");
    assert_eq!(desk.account(ana)["question"], Value::Null);
}

#[gpui::test]
fn test_player_card_header_shows_name_username_and_id(cx: &mut TestAppContext) {
    let fields = [
        ("first_name", "Alba"),
        ("username", "·Estrela·"),
        ("bandai_id", "0000123456"),
    ];
    let (mut desk, id) = Desk::with_one(&fields, cx);
    let expected = json!(["A", "Alba", "·Estrela· · ID 0000123456"]);
    assert_eq!(header(&desk.card(id)), expected);
}

#[gpui::test]
fn test_player_card_header_without_username_or_id_has_no_subline(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[("first_name", "Alba")], cx);
    assert_eq!(header(&desk.card(id)), json!(["A", "Alba", null]));
}

/// Without letters the circle has the person icon, which `looks` has a picture of.
#[gpui::test]
fn test_nameless_player_gets_a_person_icon(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    assert_eq!(header(&desk.card(id)), json!(["", "Unnamed player", null]));
}

#[gpui::test]
fn test_header_follows_edits(cx: &mut TestAppContext) {
    let (mut desk, id) = Desk::with_one(&[], cx);
    for (name, value) in [
        ("first_name", "Ana"),
        ("username", "ana_l"),
        ("bandai_id", "123"),
    ] {
        desk.leave((id, name), value);
    }
    let expected = json!(["A", "Ana", "ana_l · ID 123"]);
    assert_eq!(header(&desk.card(id)), expected);
}

#[gpui::test]
fn test_player_cards_are_reused_until_their_player_changes(cx: &mut TestAppContext) {
    let world = World::new();
    let [ana, bo] = [world.player(&[]), world.player(&[])];
    let mut desk = Desk::open(world, cx);
    let before = [ana, bo].map(|id| desk.input(id, "first_name"));
    let typed = desk.input(ana, "last_name");
    typed.update(desk.cx, |input, cx| input.set_text("being typed", cx));
    let renamed = desk.world.data.model.set_field(bo, "first_name", "Bo");
    renamed.expect("a name");
    desk.refresh();
    let after = [ana, bo].map(|id| desk.input(id, "first_name"));
    assert_eq!(after, before, "the fields on screen are the same ones");
    assert_eq!(desk.card(bo)["title"], "Bo");
    assert_eq!(desk.field(bo, "first_name")["text"], "Bo");
    assert_eq!(desk.field(ana, "last_name")["text"], "being typed");
}

#[gpui::test]
fn unit_a_player_that_cannot_be_added_is_told_and_can_be_tried_again(cx: &mut TestAppContext) {
    let mut desk = Desk::open(World::new(), cx);
    desk.world.data.fail("add_player", Some(Trouble::Database));
    desk.act(|tab, cx| tab.add(cx));
    assert_eq!(desk.said()["adding"], true);
    desk.rest();
    assert_eq!(desk.told(), [bad(BUG)]);
    let said = desk.said();
    assert_eq!(json!([said["adding"], said["cards"]]), json!([false, []]));
    desk.world.data.fail("add_player", None);
    desk.done(|tab, cx| tab.add(cx));
    assert_eq!(desk.world.players().len(), 1);
    assert_eq!(desk.said()["cards"].as_array().map(Vec::len), Some(1));
}

#[gpui::test]
fn unit_a_second_press_while_one_is_added_adds_no_other(cx: &mut TestAppContext) {
    let mut desk = Desk::open(World::new(), cx);
    desk.done(|tab, cx| {
        tab.add(cx);
        tab.add(cx);
    });
    assert_eq!(desk.world.players().len(), 1);
}

#[gpui::test]
fn unit_players_that_cannot_be_read_are_told(cx: &mut TestAppContext) {
    let world = World::new();
    world.data.fail("players", Some(Trouble::Database));
    let mut desk = Desk::open(world, cx);
    assert_eq!(desk.told(), [bad(BUG)]);
    let said = desk.said();
    assert_eq!(
        json!([said["loaded"], said["nothing"]]),
        json!([false, null])
    );
}

/// The window reads the tab again after a check only when it says it may: a card being typed in is never replaced.
#[gpui::test]
fn unit_a_card_in_use_is_never_replaced_by_the_window(cx: &mut TestAppContext) {
    let desk = Desk::open(World::new(), cx);
    let tab = desk.tab.clone();
    let refreshes = tab.read_with(desk.cx, |tab, _| {
        bounty_board_ui_shared::tab::Tab::refreshes_itself(tab)
    });
    assert!(!refreshes);
}
