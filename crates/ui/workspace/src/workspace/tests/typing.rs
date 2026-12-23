/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 13:49:57.135204
+ Revised: 	2026/12/21 10:12:10.733202
*/

//! What is being typed when the window goes, or another tab takes its place: saved before anything else happens. On a
//! real window, with the tray and the licence screen: `regression_*` in `rendered`.

use super::{
    made_up::{MadeUp, World},
    read, remembering, window,
};
use crate::{
    Stop, Tray, Workspace,
    session_end::SessionEnd,
    stop_on_quit,
    window::{Ending, Opened, leaving},
};
use bounty_board_ui_shared::tab::{Request, TabId};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use std::sync::{Arc, Mutex};

const OLD: &str = "old.example.test";
const NEW: &str = "new.example.test";

/// A world that remembers the old mail server.
fn world() -> World {
    remembering(|settings| OLD.clone_into(&mut settings.email.smtp_host))
}

/// The new mail server typed over the old one in the Settings tab, its field still in use.
fn typing<'a>(
    world: &World,
    cx: &'a mut TestAppContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    let (workspace, cx) = window(world, Tray::None, cx);
    workspace.update(cx, |workspace, cx| workspace.go_to(TabId::Settings, cx));
    read(&workspace, cx);
    let view = workspace.read_with(cx, |workspace, _| {
        workspace.tab().expect("the open tab").view()
    });
    let tab: Entity<MadeUp> = view.downcast().expect("a made-up tab");
    let input = tab.read_with(cx, |tab, cx| tab.input(cx));
    cx.update(|window, cx| window.focus(&input.read(cx).focus_handle()));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(NEW);
    input.read_with(cx, |input, _| assert_eq!(input.text(), NEW));
    assert_eq!(saved(world), OLD, "not while it is typed");
    (workspace, cx)
}

fn saved(world: &World) -> String {
    world.settings.now().email.smtp_host.clone()
}

/// Shutdown steps that write down what the settings held when they ran.
fn steps(world: &World) -> (Stop, Arc<Mutex<Vec<String>>>) {
    let held: Arc<Mutex<Vec<String>>> = Arc::default();
    let (writes, settings) = (Arc::clone(&held), world.services().settings);
    let stop: Stop = Arc::new(move |_| {
        let host = settings.current().email.smtp_host.clone();
        writes.lock().expect("the list").push(host);
    });
    (stop, held)
}

fn opened(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Opened {
    let window = cx.update(|window, _| window.window_handle());
    Opened {
        window,
        workspace: workspace.clone(),
        hidden: false,
    }
}

/// The settings close with the shutdown steps, in the same callback: the field must be saved by then.
#[gpui::test]
fn regression_quitting_saves_what_is_being_typed_before_the_shutdown_steps(
    cx: &mut TestAppContext,
) {
    let world = world();
    let (workspace, cx) = typing(&world, cx);
    let (stop, held) = steps(&world);
    let opened = opened(&workspace, cx);
    cx.update(|_, cx| stop_on_quit(Some(opened), stop, cx));
    cx.quit();
    assert_eq!(*held.lock().expect("the list"), [NEW]);
}

/// Windows ends the process as soon as it is answered.
#[gpui::test]
fn regression_the_sessions_end_saves_what_is_being_typed_before_the_shutdown_steps(
    cx: &mut TestAppContext,
) {
    let world = world();
    let (workspace, cx) = typing(&world, cx);
    let (stop, held) = steps(&world);
    let opened = opened(&workspace, cx);
    let leave = cx.update(|_, cx| leaving(opened, cx));
    let (quit, _asked) = async_channel::unbounded();
    SessionEnd::new(leave, Ending { stop, quit }).end();
    assert_eq!(*held.lock().expect("the list"), [NEW]);
    assert_eq!(world.settings.now().view.tab, "settings");
}

#[gpui::test]
fn regression_closing_the_window_saves_what_is_being_typed_while_it_is_there(
    cx: &mut TestAppContext,
) {
    let world = world();
    let (_workspace, cx) = typing(&world, cx);
    assert!(!cx.simulate_close(), "the app quits, which closes it");
    cx.run_until_parked();
    assert_eq!(saved(&world), NEW);
}

/// The window may be gone by other ways than its cross.
#[gpui::test]
fn regression_a_window_already_gone_still_saves_what_was_being_typed(cx: &mut TestAppContext) {
    let world = world();
    let (workspace, cx) = typing(&world, cx);
    cx.update(|window, _| window.remove_window());
    cx.cx
        .update_entity(&workspace, |workspace, cx| workspace.leave(cx));
    assert_eq!(saved(&world), NEW);
}

/// The other tab reads what was typed, so it is saved before that one is.
#[gpui::test]
fn regression_a_tab_the_app_opens_finds_what_was_being_typed_saved(cx: &mut TestAppContext) {
    let world = world();
    let (workspace, cx) = typing(&world, cx);
    workspace.update(cx, |workspace, cx| {
        workspace.act_on(&Request::PickHomeOnMap, cx);
    });
    assert_eq!(saved(&world), NEW);
    assert_eq!(world.settings.now().view.tab, "map");
}

/// Asked for the tab it is in, the window leaves the caret and the half-typed text alone.
#[gpui::test]
fn unit_the_tab_already_open_goes_on_being_typed_in(cx: &mut TestAppContext) {
    let world = world();
    let (workspace, cx) = typing(&world, cx);
    workspace.update(cx, |workspace, cx| {
        workspace.act_on(&Request::OpenUpdates, cx);
    });
    assert_eq!(saved(&world), OLD);
}

/// The shutdown steps run while the app quits, in gpui's quit callbacks, before it closes its windows: what they
/// release is let go of while the window is still there, and after what it remembers was saved. The window's view is
/// let go of with the window (gpui's own quit tells no `on_window_closed`).
#[gpui::test]
fn test_quitting_releases_everything_before_the_window_closes(cx: &mut TestAppContext) {
    let world = world();
    let (workspace, cx) = typing(&world, cx);
    let order: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let released = Arc::clone(&order);
    let stop: Stop = Arc::new(move |_| released.lock().expect("the list").push("released"));
    let closed = Arc::clone(&order);
    workspace.update(cx, |_, cx| {
        cx.on_release(move |_, _| closed.lock().expect("the list").push("closed"))
            .detach();
    });
    let opened = opened(&workspace, cx);
    cx.update(|_, cx| stop_on_quit(Some(opened), stop, cx));
    drop(workspace); // the window holds the only one left
    cx.quit();
    let order = order.lock().expect("the list").clone();
    assert_eq!(order, ["released", "closed"]);
    assert_eq!(saved(&world), NEW, "saved before");
}
