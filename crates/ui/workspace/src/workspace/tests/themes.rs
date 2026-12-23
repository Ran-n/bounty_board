/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.467581
+ Revised: 	2026/12/20 11:52:12.024163
*/

//! The theme live, and a settings file that can't be written. The language, shared by the whole process, is tested on
//! the pages (`rendered`), each a process of its own.

use super::{read, remembering, told, window};
use crate::Tray;
use bounty_board_core::log_capture::logs_at;
use bounty_board_i18n::{t, t_with};
use bounty_board_settings::SaveError;
use bounty_board_ui_shared::{
    messages::Kind,
    tab::TabId,
    theme::{self, Brightness, get},
};
use gpui::TestAppContext;
use std::io;
use tracing::Level;

fn denied() -> SaveError {
    SaveError::File(io::Error::from(io::ErrorKind::PermissionDenied))
}

#[gpui::test]
fn test_a_theme_change_repaints_the_page_and_rebuilds_the_tab(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (_workspace, cx) = window(&world, Tray::None, cx);
    let drawn = world.seen(TabId::Regionals).drawn;
    let ((), log) = logs_at(Level::INFO, || {
        world
            .settings
            .change(|settings| "nord".clone_into(&mut settings.theme));
        cx.run_until_parked();
    });
    let nord = get("nord").resolve(Brightness::Dark).expect("a palette");
    assert_eq!(cx.update(|_, cx| theme::active(cx).bg), nord.bg);
    assert!(world.seen(TabId::Regionals).drawn > drawn, "drawn again");
    assert_eq!(world.seen(TabId::Regionals).made, 1, "and the same tab");
    assert!(log.contains("theme applied: nord"), "{log}");
}

#[gpui::test]
fn test_only_a_theme_following_the_system_repaints_when_the_system_brightness_changes(
    cx: &mut TestAppContext,
) {
    for (id, follows) in [("gruvbox", true), ("nord", false)] {
        let world = remembering(|settings| id.clone_into(&mut settings.theme));
        let (workspace, cx) = window(&world, Tray::None, &mut *cx);
        let before = cx.update(|_, cx| theme::active(cx).bg);
        workspace.update_in(cx, |workspace, window, cx| {
            workspace.forced = Some(Brightness::Light); // the system went light
            workspace.follow_system(window, cx);
        });
        let now = cx.update(|_, cx| theme::active(cx).bg);
        assert_eq!(now != before, follows, "{id}");
    }
}

#[gpui::test]
fn test_an_unrelated_settings_change_does_not_rebuild_the_window(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    let counted = || {
        let seen = world.seen(TabId::Regionals);
        (seen.made, seen.refreshed, seen.drawn)
    };
    let before = counted();
    world.settings.change(|settings| settings.debug_log = true);
    read(&workspace, cx);
    assert_eq!(counted(), before);
}

/// The change is in place; its file is not. The window says so, with the reason in words.
#[gpui::test]
fn test_a_failed_settings_write_is_told_on_the_loop_in_words(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (_workspace, cx) = window(&world, Tray::None, cx);
    world.settings.0.fail_write(&denied());
    let words = t_with("settings.save_error", &[("error", &t("failure.os.denied"))]);
    assert_eq!(told(cx), [(Kind::Failure, words)]);
}

#[gpui::test]
fn test_nothing_is_told_once_the_window_is_closing(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    workspace.update(cx, |workspace, cx| workspace.leave(cx));
    world.settings.0.fail_write(&denied());
    assert_eq!(told(cx), []);
}
