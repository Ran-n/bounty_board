/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 17:14:07.906916
+ Revised: 	2026/12/20 17:59:24.635906
*/

//! A player deleted while they are being signed in, through the window or with a token: nothing of it outlives them.

use super::{
    desk::Desk,
    guarded::Trouble,
    sign_in_window::{held, opened, sign_in, tab},
};
use bounty_board_core::stop::StopSignal;
use bounty_board_ui_shared::fields::{InputEvent, TextInput};
use gpui::{Entity, TestAppContext};
use serde_json::Value;
use std::{sync::Arc, time::Duration};

/// The window would sign in a player who is no more; Python left it open, and what it brought went nowhere.
#[gpui::test]
fn regression_deleting_a_player_closes_the_sign_in_window_open_for_them(cx: &mut TestAppContext) {
    let (mut desk, ran, ana) = tab(|window| window.token = None, cx);
    let open = held(&desk.world);
    sign_in(&mut desk, ran);
    desk.until("the window", |desk| opened(desk).len() == 1);
    desk.act(|tab, cx| tab.ask_to_delete(Some(ran), cx));
    desk.act(|tab, cx| tab.delete(ran, cx));
    desk.until("the close", |desk| {
        desk.world.window.with(|window| window.closed) == 1
    });
    open.set();
    desk.rest();
    assert_eq!(desk.world.players().len(), 1);
    assert_eq!(desk.account(ana)["can_sign_in"], true);
}

/// TCG+ doesn't answer before the second signal is set; the first says that it was asked.
fn slow_tcg_plus(desk: &Desk<'_>) -> (StopSignal, StopSignal) {
    let (asked, answer) = (StopSignal::new(), StopSignal::new());
    let (came, wait) = (asked.clone(), answer.clone());
    let hook = move |_: &str| {
        came.set();
        wait.wait(Duration::from_secs(20));
    };
    *desk.world.api.check_hook.lock().expect("the hook") = Some(Arc::new(hook));
    (asked, answer)
}

/// Open ran's token field and send `token-1` in it.
fn send_token(desk: &mut Desk<'_>, id: i64) -> Entity<TextInput> {
    desk.toggle_token(id);
    let input = desk.token(id);
    desk.type_in(&input, "token-1", InputEvent::Submitted);
    input
}

/// A player deleted while TCG+ still checks their token: the session came back once it answered, of nobody, and its
/// account was refused to every other player.
#[gpui::test]
fn regression_deleting_a_player_ends_the_sign_in_tcg_plus_is_checking(cx: &mut TestAppContext) {
    for call in ["sign_in_with_window", "sign_in_with_token"] {
        let (mut desk, ran, ana) = tab(|_| {}, cx);
        let (asked, answer) = slow_tcg_plus(&desk);
        if call == "sign_in_with_token" {
            send_token(&mut desk, ran);
        } else {
            sign_in(&mut desk, ran);
        }
        assert!(asked.wait(Duration::from_secs(20)), "TCG+ is asked");
        desk.act(|tab, cx| tab.ask_to_delete(Some(ran), cx));
        desk.act(|tab, cx| tab.delete(ran, cx));
        desk.until("the delete", |desk| desk.world.players().len() == 1);
        answer.set();
        desk.until("the answer", |desk| desk.world.data.ended(call) == 1);
        desk.rest();
        let kept = desk.world.vault.values();
        assert!(kept.values().all(String::is_empty), "{call}: {kept:?}");
        desk.world.sign_in(ana, "token-1"); // the account is free again
        assert_eq!(desk.told(), []);
    }
}

/// The sign-in's thread only starts once the player was signed out, so the sign-out could not end it.
#[gpui::test]
fn regression_a_sign_in_that_starts_after_the_delete_leaves_no_session(cx: &mut TestAppContext) {
    for call in ["sign_in_with_window", "sign_in_with_token"] {
        for deleted in [true, false] {
            let (mut desk, ran, ana) = tab(|_| {}, cx);
            desk.world.data.hold(call);
            if call == "sign_in_with_token" {
                send_token(&mut desk, ran);
            } else {
                sign_in(&mut desk, ran);
            }
            if !deleted {
                desk.world.data.hold("delete_player"); // signed out, and not gone yet
            }
            desk.act(|tab, cx| tab.delete(ran, cx));
            desk.until("the delete", |desk| {
                let left = if deleted { 1 } else { 2 };
                let called = desk.world.data.called("delete_player") == 1;
                called && desk.world.players().len() == left
            });
            if deleted {
                desk.until("the card gone", |desk| {
                    desk.said()["cards"].as_array().map(Vec::len) == Some(1)
                });
            }
            desk.world.data.let_go(call);
            desk.until("the late sign-out", |desk| {
                desk.world.data.called("sign_out") == 2
            });
            desk.world.data.let_go("delete_player");
            desk.until("no session", |desk| {
                desk.world.vault.values().values().all(String::is_empty)
            });
            desk.rest();
            desk.world.sign_in(ana, "token-1"); // the account is free
            assert_eq!(desk.told(), [], "{call}");
        }
    }
}

/// While a player is being deleted nothing signs them in any more.
#[gpui::test]
fn unit_a_player_being_deleted_is_not_signed_in(cx: &mut TestAppContext) {
    let (mut desk, ran, _) = tab(|_| {}, cx);
    desk.world.data.hold("sign_out");
    desk.world.data.fail("sign_out", Some(Trouble::Vault));
    desk.act(|tab, cx| tab.delete(ran, cx));
    sign_in(&mut desk, ran);
    let input = send_token(&mut desk, ran);
    desk.world.data.let_go("sign_out");
    desk.rest();
    for call in ["sign_in_with_window", "sign_in_with_token"] {
        assert_eq!(desk.world.data.called(call), 0, "{call}");
    }
    // They could not be deleted, so they can be signed in again, with the same token.
    desk.act(|tab, cx| tab.ask_to_delete(None, cx));
    desk.type_in(&input, "token-1", InputEvent::Submitted);
    desk.rest();
    assert_eq!(desk.account(ran)["state"], "signed-in");
}

/// Signed out to be deleted, and still there: TCG+ said nothing against the token, which can be sent again.
#[gpui::test]
fn unit_a_sign_in_overtaken_by_a_delete_that_failed_can_be_tried_again(cx: &mut TestAppContext) {
    for call in ["sign_in_with_window", "sign_in_with_token"] {
        let (mut desk, ran, _) = tab(|_| {}, cx);
        let (asked, answer) = slow_tcg_plus(&desk);
        let by_token = call == "sign_in_with_token";
        let input = by_token.then(|| send_token(&mut desk, ran));
        if input.is_none() {
            sign_in(&mut desk, ran);
        }
        assert!(asked.wait(Duration::from_secs(20)), "TCG+ is asked");
        let trouble = Some(Trouble::Database);
        desk.world.data.fail("delete_player", trouble);
        desk.act(|tab, cx| tab.delete(ran, cx));
        desk.until("the delete", |desk| {
            desk.world.data.called("delete_player") == 1
        });
        answer.set();
        desk.rest();
        desk.act(|tab, cx| tab.ask_to_delete(None, cx));
        let said = desk.account(ran);
        let problems = [&said["problem"], &said["token"]["problem"]];
        assert_eq!(problems, [&Value::Null; 2], "{call}");
        match input {
            Some(input) => desk.type_in(&input, "token-1", InputEvent::Submitted),
            None => sign_in(&mut desk, ran),
        }
        desk.rest();
        assert_eq!(desk.account(ran)["state"], "signed-in", "{call}");
    }
}

/// Deleting another player leaves the window alone.
#[gpui::test]
fn unit_deleting_another_player_leaves_the_sign_in_window_open(cx: &mut TestAppContext) {
    let (mut desk, ran, ana) = tab(|_| {}, cx);
    let open = held(&desk.world);
    sign_in(&mut desk, ran);
    desk.act(|tab, cx| tab.ask_to_delete(Some(ana), cx));
    desk.act(|tab, cx| tab.delete(ana, cx));
    desk.until("the delete", |desk| desk.world.players().len() == 1);
    assert_eq!(desk.account(ran)["state"], "waiting");
    open.set();
    desk.rest();
    assert_eq!(desk.world.window.with(|window| window.closed), 0);
}
