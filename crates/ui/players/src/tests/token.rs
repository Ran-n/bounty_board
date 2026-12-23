/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.276863
+ Revised: 	2026/12/20 16:18:47.962889
*/

//! The token copied by hand from the TCG+ site: the field that opens under a card's header.

use super::{
    desk::{Desk, good},
    guarded::Trouble,
    sign_in::{OFFLINE, REFUSED, listed},
    world::World,
};
use bounty_board_entries::{Area, SignInWindowError};
use bounty_board_ui_shared::fields::InputEvent;
use gpui::TestAppContext;
use serde_json::Value;

/// The tab with ana's token field open.
fn token_open<'a>(world: World, ana: i64, cx: &'a mut TestAppContext) -> Desk<'a> {
    let mut desk = Desk::open(world, cx);
    desk.toggle_token(ana);
    desk
}

/// Type `text` in ana's token field and leave it, until TCG+ answered.
fn send(desk: &mut Desk<'_>, ana: i64, text: &str) {
    let input = desk.token(ana);
    desk.type_in(&input, text, InputEvent::Left);
    desk.rest();
}

/// What is wrong with the token typed for `id`.
fn problem(desk: &mut Desk<'_>, id: i64) -> Value {
    desk.account(id)["token"]["problem"].take()
}

fn sent(desk: &Desk<'_>) -> usize {
    desk.world.data.called("sign_in_with_token")
}

#[gpui::test]
fn test_pasted_token(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    send(&mut desk, ana, "nonsense");
    assert_eq!(problem(&mut desk, ana), REFUSED);
    send(&mut desk, ana, "token-2");
    let account = desk.account(ana);
    assert_eq!(account["pill"], "TCG+ · Signed in as Ana");
    assert_eq!(account["token"], Value::Null, "the field is gone");
    assert_eq!(desk.told(), [good("ana: Signed in as Ana.")]);
}

#[gpui::test]
fn test_pasted_token_of_another_player(cx: &mut TestAppContext) {
    let (world, ran, ana) = listed();
    world.sign_in(ran, "token-1");
    let mut desk = token_open(world, ana, cx);
    send(&mut desk, ana, "token-1");
    let problem = problem(&mut desk, ana);
    let problem = problem.as_str().expect("a problem");
    assert!(problem.starts_with("That TCG+ account is already ran's"));
}

#[gpui::test]
fn test_a_rejected_token_is_sent_once_though_enter_fires_submit_then_blur(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    let input = desk.token(ana);
    desk.type_in(&input, "bad", InputEvent::Submitted);
    desk.rest();
    desk.type_in(&input, "bad", InputEvent::Left);
    desk.rest();
    assert_eq!(sent(&desk), 1);
    assert_eq!(problem(&mut desk, ana), REFUSED);
    let dimmed = desk.account(ana)["token"]["checking"].take();
    assert_eq!(dimmed, false);
    send(&mut desk, ana, "better");
    assert_eq!(sent(&desk), 2, "an edited token is worth trying");
}

#[gpui::test]
fn test_a_token_that_failed_offline_can_be_sent_again_unchanged(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    let call = "sign_in_with_token";
    desk.world.data.fail(call, Some(Trouble::Offline));
    for tries in 1..=2 {
        send(&mut desk, ana, "token-2");
        assert_eq!(sent(&desk), tries);
        assert_eq!(problem(&mut desk, ana), OFFLINE);
    }
}

#[gpui::test]
fn test_a_token_is_checked_off_the_ui_with_the_field_dimmed(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    let input = desk.token(ana);
    desk.world.data.hold("sign_in_with_token");
    desk.type_in(&input, "token-2", InputEvent::Submitted);
    desk.type_in(&input, "token-2", InputEvent::Left); // the same Enter: nothing more to send while it is out
    assert_eq!(desk.account(ana)["token"]["checking"], true);
    desk.world.data.let_go("sign_in_with_token");
    desk.rest();
    assert_eq!(sent(&desk), 1);
    assert_eq!(desk.account(ana)["state"], "signed-in");
}

#[gpui::test]
fn test_an_empty_token_does_nothing(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    send(&mut desk, ana, "   ");
    assert_eq!(sent(&desk), 0);
    assert_eq!(problem(&mut desk, ana), Value::Null);
}

#[gpui::test]
fn test_a_token_with_tcg_plus_down(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    let call = "sign_in_with_token";
    desk.world.data.fail(call, Some(Trouble::Offline));
    send(&mut desk, ana, "token-2");
    assert_eq!(problem(&mut desk, ana), OFFLINE);
}

/// Why the window failed stood on the card while a token was tried, and beside why that was refused.
#[gpui::test]
fn regression_why_the_window_failed_goes_once_a_token_is_sent(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let error = SignInWindowError("no WebView2".to_owned());
    world.window.with(|window| window.error = Some(error));
    let mut desk = Desk::open(world, cx);
    desk.done(|tab, cx| tab.open_sign_in(ana, None, cx));
    let window_failed = "Couldn't show the sign-in window. Use a token instead.";
    desk.toggle_token(ana);
    send(&mut desk, ana, " ");
    assert_eq!(desk.account(ana)["problem"], window_failed, "nothing sent");
    desk.world.data.hold("sign_in_with_token");
    let input = desk.token(ana);
    desk.type_in(&input, "nonsense", InputEvent::Submitted);
    let account = desk.account(ana);
    assert_eq!(account["token"]["checking"], true);
    assert_eq!(account["problem"], Value::Null, "this is the next try");
    desk.world.data.let_go("sign_in_with_token");
    desk.rest();
    assert_eq!(desk.account(ana)["problem"], Value::Null);
    assert_eq!(problem(&mut desk, ana), REFUSED);
}

#[gpui::test]
fn test_closing_the_token_field(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    assert!(desk.account(ana)["token"].is_object());
    desk.toggle_token(ana);
    assert_eq!(desk.account(ana)["token"], Value::Null);
}

#[gpui::test]
fn test_a_token_field_closed_and_opened_again_starts_empty(cx: &mut TestAppContext) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    let input = desk.token(ana);
    input.update(desk.cx, |input, cx| input.set_text("left behind", cx));
    desk.toggle_token(ana);
    desk.toggle_token(ana);
    assert_eq!(desk.account(ana)["token"]["text"], "");
}

/// The player was signed in meanwhile in the window, or the field closed: what TCG+ says of the token still counts.
#[gpui::test]
fn unit_a_token_field_closed_before_tcg_plus_answers_says_nothing_of_a_refusal(
    cx: &mut TestAppContext,
) {
    let (world, _, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    let input = desk.token(ana);
    desk.world.data.hold("sign_in_with_token");
    desk.type_in(&input, "nonsense", InputEvent::Submitted);
    desk.until("the check", |desk| sent(desk) == 1);
    desk.toggle_token(ana);
    desk.toggle_token(ana);
    desk.world.data.let_go("sign_in_with_token");
    let (asked, _) = (input.downgrade(), drop(input));
    desk.until("the answer", |_| asked.upgrade().is_none());
    assert_eq!(problem(&mut desk, ana), Value::Null, "the new field's");
}

#[gpui::test]
fn test_a_token_being_typed_survives_another_players_sign_in(cx: &mut TestAppContext) {
    let (world, ran, ana) = listed();
    let mut desk = token_open(world, ana, cx);
    let input = desk.token(ana);
    input.update(desk.cx, |input, cx| input.set_text("half-typed", cx));
    let over = Some(Area::new(0, 0, 10, 10));
    desk.act(|tab, cx| tab.open_sign_in(ran, over, cx));
    assert_eq!(desk.token(ana), input);
    assert_eq!(desk.account(ana)["token"]["text"], "half-typed");
    desk.rest();
    assert_eq!(desk.token(ana), input);
    assert_eq!(desk.account(ana)["token"]["text"], "half-typed");
}
