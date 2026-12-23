/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:21:36.213888
+ Revised: 	2026/12/20 17:14:08.350862
*/

//! Signing in through TCG+'s own page in a window over the app, of which there is one at a time.

use super::{
    desk::{Desk, good},
    guarded::Trouble,
    sign_in::{OFFLINE, REFUSED, listed},
    world::World,
};
use bounty_board_core::{
    log_capture::{logs, logs_at},
    stop::StopSignal,
};
use bounty_board_entries::{Area, SignInWindowError, testing::WindowState};
use gpui::TestAppContext;
use serde_json::{Value, json};

const OVER: Area = Area {
    left: 100,
    top: 50,
    width: 1200,
    height: 900,
};

/// Both players' cards, and the window behaving as `window` sets it.
pub fn tab<'a>(
    window: impl FnOnce(&mut WindowState),
    cx: &'a mut TestAppContext,
) -> (Desk<'a>, i64, i64) {
    let (world, ran, ana) = listed();
    world.window.with(window);
    (Desk::open(world, cx), ran, ana)
}

/// The window stays open until the signal is set.
pub fn held(world: &World) -> StopSignal {
    let open = StopSignal::new();
    world.window.with(|window| window.hold = Some(open.clone()));
    open
}

pub fn sign_in(desk: &mut Desk<'_>, id: i64) {
    desk.act(|tab, cx| tab.open_sign_in(id, Some(OVER), cx));
}

/// Where each window opened over.
pub fn opened(desk: &Desk<'_>) -> Vec<Option<Area>> {
    desk.world.window.with(|window| window.opened.clone())
}

#[gpui::test]
fn test_sign_in_window(cx: &mut TestAppContext) {
    let (mut desk, ran, ana) = tab(|window| window.token = Some("token-2".to_owned()), cx);
    let open = held(&desk.world);
    sign_in(&mut desk, ana);
    let said = desk.account(ana);
    let waiting = "TCG+ · Sign in in the TCG+ window…";
    assert_eq!([&said["state"], &said["pill"]], ["waiting", waiting]);
    let other = desk.account(ran);
    assert_eq!(other["can_sign_in"], false, "one window at a time");
    open.set();
    desk.rest();
    assert_eq!(desk.account(ana)["pill"], "TCG+ · Signed in as Ana");
    assert_eq!(desk.told(), [good("ana: Signed in as Ana.")]);
    assert_eq!(desk.account(ran)["can_sign_in"], true);
    assert_eq!(opened(&desk), [Some(OVER)]);
}

#[gpui::test]
fn test_sign_in_window_closed_first(cx: &mut TestAppContext) {
    let (mut desk, ran, ana) = tab(|window| window.token = None, cx);
    sign_in(&mut desk, ran);
    desk.rest();
    let said = desk.account(ran);
    let expected = json!(["signed-out", null]);
    assert_eq!(json!([said["state"], said["problem"]]), expected);
    assert_eq!(desk.told(), []);
    assert_eq!(desk.account(ana)["can_sign_in"], true);
}

#[gpui::test]
fn test_sign_in_window_that_cannot_open(cx: &mut TestAppContext) {
    let error = SignInWindowError("no WebView2".to_owned());
    let (mut desk, ran, _) = tab(|window| window.error = Some(error), cx);
    sign_in(&mut desk, ran);
    desk.rest();
    let expected = "Couldn't show the sign-in window. Use a token instead.";
    assert_eq!(desk.account(ran)["problem"], expected);
    let open = held(&desk.world);
    sign_in(&mut desk, ran);
    let again = desk.account(ran)["problem"].take();
    assert_eq!(again, Value::Null, "a new try starts afresh");
    open.set();
    desk.rest();
}

/// The words say whose the account is; on the card, and never in the log.
#[gpui::test]
fn test_sign_in_window_with_another_players_account(cx: &mut TestAppContext) {
    let (world, ran, ana) = listed();
    world.sign_in(ran, "token-1");
    let mut desk = Desk::open(world, cx);
    let ((), log) = logs_at(tracing::Level::TRACE, || {
        sign_in(&mut desk, ana); // signs in as Ran's token-1
        desk.rest();
    });
    let said = desk.account(ana);
    let problem = said["problem"].as_str().expect("a problem");
    assert!(problem.starts_with("That TCG+ account is already ran's"));
    assert_eq!(said["state"], "signed-out");
    assert_eq!(desk.told(), []);
    assert!(!log.contains("already ran's"), "{log}");
}

#[gpui::test]
fn test_sign_in_window_token_refused(cx: &mut TestAppContext) {
    let (mut desk, ran, _) = tab(|window| window.token = Some("nonsense".to_owned()), cx);
    sign_in(&mut desk, ran);
    desk.rest();
    assert_eq!(desk.account(ran)["problem"], REFUSED);
}

#[gpui::test]
fn test_sign_in_window_with_tcg_plus_down(cx: &mut TestAppContext) {
    let (mut desk, ran, _) = tab(|_| {}, cx);
    let call = "sign_in_with_window";
    desk.world.data.fail(call, Some(Trouble::Offline));
    sign_in(&mut desk, ran);
    desk.rest();
    assert_eq!(desk.account(ran)["problem"], OFFLINE);
}

#[gpui::test]
fn test_an_unexpected_sign_in_error_is_logged_and_sign_in_works_again(cx: &mut TestAppContext) {
    let expected =
        "Sign-in failed: Something went wrong inside the app. The details are in the log.";
    let (mut desk, ran, ana) = tab(|_| {}, cx);
    for trouble in [Trouble::Bug, Trouble::Database] {
        let call = "sign_in_with_window";
        desk.world.data.fail(call, Some(trouble));
        let ((), log) = logs(|| {
            sign_in(&mut desk, ran);
            desk.rest();
        });
        assert_eq!(desk.account(ran)["problem"], expected);
        assert!(log.contains("ERROR"), "{trouble:?}: {log}");
        for id in [ran, ana] {
            assert_eq!(desk.account(id)["can_sign_in"], true);
        }
    }
}

#[gpui::test]
fn test_sign_in_window_finished_after_the_app_closed_is_logged(cx: &mut TestAppContext) {
    let (mut desk, ran, _) = tab(|_| {}, cx);
    let open = held(&desk.world);
    let ((), log) = logs_at(tracing::Level::INFO, || {
        sign_in(&mut desk, ran);
        let Desk { world, tab, cx } = desk;
        let gone = tab.downgrade();
        drop(tab);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        assert!(gone.upgrade().is_none(), "the window went, its tab with it");
        open.set();
        let signed_in = || world.data.model.accounts().expect("the accounts").len();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while signed_in() == 0 {
            assert!(std::time::Instant::now() < deadline, "never signed in");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        // The answer is on its way then: nothing is left that could say when it came.
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            cx.run_until_parked();
        }
    });
    let expected = format!("TCG+ sign-in of player {ran} not shown: its window is closed");
    assert!(log.contains(&expected), "{log}");
}

#[gpui::test]
fn test_a_second_sign_in_while_one_window_is_open_does_nothing(cx: &mut TestAppContext) {
    let (mut desk, ran, ana) = tab(|_| {}, cx);
    let open = held(&desk.world);
    sign_in(&mut desk, ana);
    desk.until("the window", |desk| opened(desk).len() == 1);
    sign_in(&mut desk, ran);
    assert_eq!(desk.account(ana)["state"], "waiting");
    assert_eq!(desk.account(ran)["state"], "signed-out");
    open.set();
    desk.rest();
    assert_eq!(opened(&desk).len(), 1);
}

#[gpui::test]
fn test_sign_in_window_without_the_app_position(cx: &mut TestAppContext) {
    let (mut desk, ran, _) = tab(|_| {}, cx);
    desk.done(|tab, cx| tab.open_sign_in(ran, None, cx));
    assert_eq!(opened(&desk), [None]);
}

#[gpui::test]
fn test_cancel_closes_the_sign_in_window(cx: &mut TestAppContext) {
    let (mut desk, ran, _) = tab(|window| window.token = None, cx);
    let open = held(&desk.world);
    sign_in(&mut desk, ran);
    desk.act(|tab, cx| tab.cancel_sign_in(cx));
    desk.until("the close", |desk| {
        desk.world.window.with(|window| window.closed) == 1
    });
    open.set(); // which is what closing it does
    desk.rest();
    assert_eq!(desk.account(ran)["state"], "signed-out");
}

#[gpui::test]
fn test_cancelling_the_sign_in_window_closes_it_off_the_ui_with_cancel_dimmed(
    cx: &mut TestAppContext,
) {
    let (mut desk, ana, _) = tab(|window| window.token = None, cx);
    let open = held(&desk.world);
    desk.world.data.hold("close_sign_in_window");
    sign_in(&mut desk, ana);
    desk.act(|tab, cx| {
        tab.cancel_sign_in(cx);
        tab.cancel_sign_in(cx);
    });
    let closed = |desk: &Desk<'_>| desk.world.window.with(|window| window.closed);
    assert_eq!(desk.account(ana)["closing"], true);
    assert_eq!(closed(&desk), 0);
    desk.world.data.let_go("close_sign_in_window");
    desk.until("the close", |desk| desk.account(ana)["closing"] == false);
    assert_eq!(closed(&desk), 1, "pressed twice, closed once");
    open.set();
    desk.rest();
}
