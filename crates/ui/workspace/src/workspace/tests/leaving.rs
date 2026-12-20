/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.090886
+ Revised: 	2026/12/20 13:05:19.602888
*/

//! What the window remembers, and the ways to put it away.

use super::{read, remembering, window};
use crate::Tray;
use bounty_board_core::log_capture::logs_at;
use bounty_board_settings::{LoadProblem, view_state::WindowPlacement};
use bounty_board_ui_shared::tab::TabId;
use gpui::{TestAppContext, px, size};
use tracing::Level;

/// Without a tray icon nobody could bring a hidden window back; without the setting, the cross closes.
#[gpui::test]
fn unit_the_cross_closes_unless_the_tray_and_the_setting_keep_the_window(cx: &mut TestAppContext) {
    for (close_to_tray, tray) in [(true, Tray::None), (false, Tray::Shown)] {
        let world = remembering(|settings| settings.close_to_tray = close_to_tray);
        let (_workspace, cx) = window(&world, tray, &mut *cx);
        assert!(cx.simulate_close(), "{tray:?}");
    }
}

#[gpui::test]
fn unit_what_is_open_and_where_the_window_is_are_saved_together(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    cx.simulate_keystrokes("a");
    workspace.update(cx, |workspace, cx| workspace.go_to(TabId::Events, cx));
    read(&workspace, cx);
    cx.simulate_keystrokes("b");
    cx.simulate_resize(size(px(1400.0), px(900.0)));
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    let settings = world.settings.now();
    let view = &settings.view;
    assert_eq!(view.regionals.query, "a");
    assert_eq!(view.events.query, "b");
    assert_eq!(view.tab, "events");
    assert_eq!(view.window.opening_size(), (1400.0, 900.0));
}

/// Windows moves a window it minimizes, and gpui then says it isn't maximized: the next start opened small. On a real
/// window: `regression_a_maximized_window_that_is_minimized_opens_maximized_again` in the app's desktop tests.
#[gpui::test]
fn regression_a_minimized_window_keeps_the_place_it_goes_back_to(cx: &mut TestAppContext) {
    let world = remembering(|settings| settings.view.window.maximized = true);
    let (workspace, cx) = window(&world, Tray::None, cx);
    let before = world.settings.now().view.window.clone();
    workspace.update(cx, |workspace, _| workspace.is_minimized = |_| true);
    cx.simulate_resize(size(px(160.0), px(28.0)));
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    assert_eq!(world.settings.now().view.window, before);
}

#[gpui::test]
fn unit_a_window_nobody_moved_keeps_letting_the_system_place_it(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    let placement = &world.settings.now().view.window;
    assert_eq!(*placement, WindowPlacement::default());
}

#[gpui::test]
fn test_the_window_state_is_saved_without_a_shell(cx: &mut TestAppContext) {
    let world = remembering(|settings| "map".clone_into(&mut settings.view.tab));
    world.data.with(|model| model.licensed = false);
    let (workspace, cx) = window(&world, Tray::None, cx);
    cx.simulate_resize(size(px(1500.0), px(820.0)));
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    let view = &world.settings.now().view;
    assert_eq!(view.window.opening_size(), (1500.0, 820.0));
    assert_eq!(view.tab, "map", "there were no tabs to say another");
}

#[gpui::test]
fn test_window_events_other_than_moves_and_close_are_ignored(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::Shown, cx);
    let before = world.settings.now();
    cx.deactivate_window();
    cx.run_until_parked();
    assert!(!workspace.read_with(cx, |workspace, _| workspace.leaving));
    assert_eq!(world.settings.now(), before, "nothing was saved");
}

/// A worker that finishes while the window closes tells nobody, and fails nowhere.
#[gpui::test]
fn test_refresh_after_the_window_closed_is_skipped(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    let before = world.seen(TabId::Regionals).refreshed;
    let ((), log) = logs_at(Level::DEBUG, || {
        world.data.tell();
        cx.run_until_parked();
    });
    assert_eq!(world.seen(TabId::Regionals).refreshed, before);
    assert!(log.contains("the window is closing"), "{log}");
    cx.update(|window, _| window.remove_window());
    drop(workspace);
    cx.run_until_parked();
    world.data.tell();
}

#[gpui::test]
fn unit_a_refused_save_is_logged_and_the_window_goes_all_the_same(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    *world.settings.0.problem.lock().expect("the problem") = Some(LoadProblem::Locked);
    let ((), log) = logs_at(Level::ERROR, || {
        workspace.update(cx, |workspace, cx| workspace.leave(cx));
    });
    assert!(log.contains("could not save the window state"), "{log}");
    assert!(workspace.read_with(cx, |workspace, _| workspace.leaving));
}

#[gpui::test]
fn unit_the_state_is_saved_once_whichever_way_out_comes_first(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    world
        .settings
        .change(|settings| "stores".clone_into(&mut settings.view.tab));
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    assert_eq!(world.settings.now().view.tab, "stores");
}
