/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:29:29.823071
+ Revised: 	2026/12/20 15:29:29.823071
*/

//! A withdrawal TCG+ won't take from the app, done on the event's page in the TCG+ window.

use super::{
    entering::call,
    made_up::{ANA, PLACE, RAN, World},
    shown::{Log, Shown},
};
use crate::{messages::Kind, tests::until};
use bounty_board_core::{failures::SourceError, log_capture::logs_at, stop::StopSignal};
use bounty_board_entries::{EntryOutcome, EntryResult, SignInWindowError};
use gpui::TestAppContext;
use std::sync::Arc;
use tracing::Level;

const PAGE: &str = "https://www.bandai-tcg-plus.com/event/1";

/// Ana registered at event 1, then "Cancel entry" clicked; TCG+ won't take it from the app.
fn left_to_the_site(world: World, cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = Shown::new(world, cx);
    shown.click("entry-1-2");
    let to_the_site = EntryResult::new(EntryOutcome::CancelOnSite);
    shown
        .world
        .api
        .with(|state| state.cancel_answer = to_the_site);
    shown.click("entry-1-2");
    shown.press("entry-1-cancel");
    shown
}

/// As [`left_to_the_site`], once the TCG+ window closed and its answer is told.
fn done_on_the_site(world: World, cx: &mut TestAppContext) -> Shown<'_> {
    let mut shown = left_to_the_site(world, cx);
    shown.settle();
    shown
}

/// Waits until the TCG+ window is open.
fn window_opens(shown: &mut Shown<'_>) {
    let window = Arc::clone(&shown.world.window);
    until(shown.cx, "the TCG+ window", |_| {
        window.with(|state| !state.opened.is_empty())
    });
}

#[gpui::test]
fn test_a_cancellation_tcg_plus_wont_take_is_done_on_its_page_in_the_app(cx: &mut TestAppContext) {
    let world = World::both();
    let hold = StopSignal::new();
    let api = Arc::clone(&world.api);
    world.window.with(|state| {
        state.hold = Some(hold.clone());
        state.on_visit = Some(Arc::new(move || {
            api.with(|state| state.entries.get_mut("bnid-2").map(|ids| ids.remove(&1)));
        }));
    });
    let mut shown = left_to_the_site(world, cx);
    window_opens(&mut shown);
    let told = shown.told().pop().expect("a message");
    assert!(
        told.0 == Kind::Done && told.1.contains("Cancel it on the TCG+ page that opens"),
        "{told:?}"
    );
    assert_eq!(shown.chip(1, ANA)["busy"], true, "waits for the window");
    shown.press("entry-1-2");
    assert_eq!(shown.chip(1, ANA)["busy"], true, "and takes no click");
    hold.set();
    shown.settle();
    let (visits, opened) = shown
        .world
        .window
        .with(|state| (state.visits.clone(), state.opened.clone()));
    assert_eq!(visits, [("token-2".to_owned(), PAGE.to_owned())]);
    assert_eq!(opened, [Some(PLACE)]);
    let message = shown.message();
    assert!(
        message.starts_with("ana's entry at Dragon Cards"),
        "{message}"
    );
    let ana = shown.chip(1, ANA);
    assert!(ana["look"] == "enter" && ana["busy"] == false, "{ana}");
    assert_eq!(shown.cx.opened_url(), None);
}

#[gpui::test]
fn test_closing_the_tcg_plus_page_without_cancelling_says_so(cx: &mut TestAppContext) {
    let mut shown = done_on_the_site(World::both(), cx);
    let message = shown.message();
    assert!(
        message.starts_with("ana is still entered at Dragon Cards"),
        "{message}"
    );
    let ana = shown.chip(1, ANA);
    assert!(ana["look"] == "entered" && ana["busy"] == false, "{ana}");
    let expected = [call("register", "Ana", 1), call("cancel", "Ana", 1)];
    assert_eq!(shown.world.calls(), expected);
}

#[gpui::test]
fn test_a_tcg_plus_window_that_cannot_open_falls_back_to_the_browser(cx: &mut TestAppContext) {
    let world = World::both();
    let missing = SignInWindowError("no WebView2".to_owned());
    world.window.with(|state| state.error = Some(missing));
    let mut shown = done_on_the_site(world, cx);
    let message = shown.message();
    assert!(
        message.starts_with("Couldn't show the TCG+ window. Opening the event in your browser"),
        "{message}"
    );
    assert_eq!(shown.cx.opened_url().as_deref(), Some(PAGE));
    let ana = shown.chip(1, ANA);
    assert!(ana["look"] == "entered" && ana["busy"] == false, "{ana}");
}

#[gpui::test]
fn test_tcg_plus_down_after_the_page_is_shown(cx: &mut TestAppContext) {
    let world = World::both();
    let api = Arc::clone(&world.api);
    let offline = move || {
        let offline = SourceError::Unreachable("offline".to_owned());
        api.with(|state| state.down = Some(offline));
    };
    world
        .window
        .with(|state| state.on_visit = Some(Arc::new(offline)));
    let mut shown = done_on_the_site(world, cx);
    assert_eq!(
        shown.message(),
        "Couldn't reach TCG+. Check the internet connection and try again in a while."
    );
    assert_eq!(shown.chip(1, ANA)["busy"], false);
}

#[gpui::test]
fn test_a_session_gone_after_the_page_drops_the_chip(cx: &mut TestAppContext) {
    let world = World::both();
    let api = Arc::clone(&world.api);
    let signed_out = move || {
        api.with(|state| state.valid.remove("token-2"));
    };
    world
        .window
        .with(|state| state.on_visit = Some(Arc::new(signed_out)));
    let mut shown = done_on_the_site(world, cx);
    let message = shown.message();
    assert!(message.contains("TCG+ signed ana out"), "{message}");
    assert!(shown.chip_of(1, ANA).is_none() && shown.chip_of(1, RAN).is_some());
}

#[gpui::test]
fn test_a_bug_while_cancelling_on_the_page_frees_the_chip(cx: &mut TestAppContext) {
    let world = World::both();
    let bug = || panic!("division by zero");
    world
        .window
        .with(|state| state.on_visit = Some(Arc::new(bug)));
    let (mut shown, log) = logs_at(Level::ERROR, || done_on_the_site(world, cx));
    assert_eq!(
        shown.message(),
        "Something went wrong inside the app. The details are in the log."
    );
    assert!(log.contains("failed"), "{log}");
    assert_eq!(shown.chip(1, ANA)["busy"], false);
}

#[gpui::test]
fn test_the_cancel_outcome_is_dropped_when_the_app_closed_meanwhile(cx: &mut TestAppContext) {
    let world = World::both();
    let hold = StopSignal::new();
    world.window.with(|state| state.hold = Some(hold.clone()));
    let log = Log::default();
    let _listening = log.listen();
    let mut shown = left_to_the_site(world, cx);
    window_opens(&mut shown);
    let cx = shown.close();
    hold.set();
    let dropped = "on the site not shown: its window is closed";
    log.wait_for(dropped, cx);
}
