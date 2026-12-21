/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.326386
+ Revised: 	2026/12/21 09:00:33.489402
*/

//! Going from one tab to another, what a hidden one costs, who hears a key, and what a tab may ask of the window.

use super::{
    made_up::{MadeUp, World},
    read, remembering, told, window,
};
use crate::{Tray, Workspace};
use bounty_board_ui_shared::tab::{MapTarget, Request, TabId};
use gpui::{Entity, TestAppContext, VisualTestContext};

fn open(workspace: &Entity<Workspace>, tab: TabId, cx: &mut VisualTestContext) {
    workspace.update(cx, |workspace, cx| workspace.go_to(tab, cx));
    read(workspace, cx);
}

fn act(workspace: &Entity<Workspace>, asked: &Request, cx: &mut VisualTestContext) {
    workspace.update(cx, |workspace, cx| workspace.act_on(asked, cx));
    read(workspace, cx);
}

fn shown(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> TabId {
    workspace.read_with(cx, |workspace, _| workspace.open)
}

/// The data changed, and the window followed.
fn change(world: &World, workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    world.data.tell();
    read(workspace, cx);
}

#[gpui::test]
fn test_shell_navigates_and_shows_status(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    assert_eq!(shown(&workspace, cx), TabId::Regionals);
    let status = workspace.read_with(cx, |workspace, _| workspace.status().0);
    assert!(status.starts_with("Checked"), "{status}");
    for tab in TabId::ALL {
        open(&workspace, tab, cx);
        assert_eq!(shown(&workspace, cx), tab);
        assert_eq!(world.settings.now().view.tab, tab.key(), "remembered");
    }
    let before = world.seen(TabId::Settings).refreshed;
    change(&world, &workspace, cx);
    assert_eq!(world.seen(TabId::Settings).refreshed, before, "left as is");
    act(&workspace, &Request::CheckNow, cx);
    let activity = workspace.read_with(cx, |workspace, _| workspace.services.data.activity());
    assert!(activity.busy() && !activity.may_check());
    assert_eq!(world.data.with(|model| model.checks), 1);
}

#[gpui::test]
fn test_visited_tabs_stay_in_the_page_and_only_the_open_one_shows(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    cx.simulate_keystrokes("a b");
    open(&workspace, TabId::Settings, cx);
    let drawn = world.seen(TabId::Regionals).drawn;
    assert!(world.seen(TabId::Settings).drawn > 0);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(world.seen(TabId::Regionals).drawn, drawn, "out of sight");
    open(&workspace, TabId::Regionals, cx);
    let tournaments = world.seen(TabId::Regionals);
    assert!(tournaments.drawn > drawn);
    assert_eq!(tournaments.keys, "ab", "as it was left");
    assert_eq!(tournaments.made, 1, "the same tab, not another one");
}

#[gpui::test]
fn test_hidden_tabs_are_left_out_of_page_updates(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    open(&workspace, TabId::Settings, cx);
    let hidden = || {
        let seen = world.seen(TabId::Regionals);
        (seen.drawn, seen.refreshed)
    };
    let before = hidden();
    change(&world, &workspace, cx);
    assert_eq!(hidden(), before, "neither drawn nor read while hidden");
    open(&workspace, TabId::Regionals, cx);
    assert_eq!(hidden().1, before.1 + 1, "read again when shown");
}

#[gpui::test]
fn test_page_updates_skip_hidden_tabs_and_send_their_changes_once_shown(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    open(&workspace, TabId::Events, cx);
    let events = workspace.read_with(cx, |workspace, _| {
        workspace.tab().expect("the open tab").view()
    });
    let events: Entity<MadeUp> = events.downcast().expect("a made-up tab");
    open(&workspace, TabId::Regionals, cx);
    let drawn = world.seen(TabId::Events).drawn;
    events.update(cx, |_, cx| cx.notify()); // it changed while hidden
    cx.run_until_parked();
    assert_eq!(world.seen(TabId::Events).drawn, drawn);
    open(&workspace, TabId::Events, cx);
    assert!(world.seen(TabId::Events).drawn > drawn);
}

#[gpui::test]
fn test_a_refresh_redraws_the_open_tab_unless_it_is_edited_in_place(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    let before = world.seen(TabId::Regionals).refreshed;
    change(&world, &workspace, cx);
    assert_eq!(world.seen(TabId::Regionals).refreshed, before + 1);
    open(&workspace, TabId::Players, cx);
    let before = world.seen(TabId::Players).refreshed;
    change(&world, &workspace, cx);
    assert_eq!(world.seen(TabId::Players).refreshed, before);
}

#[gpui::test]
fn test_a_refresh_redraws_the_shell_and_the_page(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    let counted = || {
        let reads = world.data.with(|model| model.reads);
        (world.seen(TabId::Regionals).drawn, reads)
    };
    let before = counted();
    world.data.with(|model| {
        let log = model.log.as_mut().expect("a log");
        log.unread = 5;
    });
    for _ in 0..20 {
        world.data.tell(); // a burst is one refresh or a few, not twenty
    }
    read(&workspace, cx);
    let after = counted();
    assert!(after.0 > before.0 && after.1 > before.1);
    assert!(after.1 - before.1 < 5, "{} reads", after.1 - before.1);
    let unread = workspace.read_with(cx, |workspace, _| workspace.unread());
    assert_eq!(unread, 5);
}

#[gpui::test]
fn test_shell_ignores_an_unknown_saved_tab(cx: &mut TestAppContext) {
    let world = remembering(|settings| "gone".clone_into(&mut settings.view.tab));
    let (workspace, cx) = window(&world, Tray::None, cx);
    assert_eq!(shown(&workspace, cx), TabId::Regionals);
    assert_eq!(
        world.settings.now().view.tab,
        "gone",
        "kept until one opens"
    );
}

#[gpui::test]
fn unit_the_window_opens_on_the_tab_it_was_left_on(cx: &mut TestAppContext) {
    let world = remembering(|settings| "events".clone_into(&mut settings.view.tab));
    let (workspace, cx) = window(&world, Tray::None, cx);
    assert_eq!(shown(&workspace, cx), TabId::Events);
    assert_eq!(world.seen(TabId::Events).refreshed, 1);
    assert_eq!(world.seen(TabId::Regionals).refreshed, 0);
}

#[gpui::test]
fn test_the_shell_hands_keys_to_the_tab_shown_only(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    cx.simulate_keystrokes("right");
    assert_eq!(world.seen(TabId::Products).keys, "");
    assert_eq!(world.seen(TabId::Regionals).keys, "right", "the one shown");
    open(&workspace, TabId::Products, cx);
    let drawn = world.seen(TabId::Products).drawn;
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(world.seen(TabId::Products).keys, "right");
    assert!(world.seen(TabId::Products).drawn > drawn);
}

#[gpui::test]
fn test_a_tab_that_takes_no_keys_ignores_them(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    open(&workspace, TabId::Stores, cx);
    let drawn = world.seen(TabId::Stores).drawn;
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(world.seen(TabId::Stores).drawn, drawn);
}

#[gpui::test]
fn unit_a_map_button_opens_the_map_tab_on_its_place(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    let target = MapTarget::Store {
        id: 9,
        located: true,
        address: "Vigo".to_owned(),
    };
    act(&workspace, &Request::ShowOnMap(target.clone()), cx);
    assert_eq!(world.asked(), [format!("focus {target:?}")]);
    assert_eq!(shown(&workspace, cx), TabId::Map);
    open(&workspace, TabId::Settings, cx);
    act(&workspace, &Request::PickHomeOnMap, cx);
    assert_eq!(world.asked()[1], "pick home");
    assert_eq!(shown(&workspace, cx), TabId::Map);
    assert_eq!(told(cx), []);
}

/// A window whose Map tab isn't there to be asked: a located place stays in the window and is never sent to Google
/// Maps; the place is logged.
#[gpui::test]
fn test_a_map_button_with_no_map_wired_never_opens_google_maps(cx: &mut TestAppContext) {
    use bounty_board_core::log_capture::logs_at;
    let world = remembering(|_| ());
    bounty_board_i18n::choose("en");
    let setup = crate::Setup {
        make_parts: crate::empty::make_parts(),
        ..super::setup(&world, Tray::None)
    };
    let placement = world.settings.now().view.window.clone();
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::new(setup, placement, window, cx));
    read(&workspace, cx);
    let target = MapTarget::Tournament {
        id: 1,
        located: true,
        address: "Porto, Portugal".to_owned(),
    };
    let ((), log) = logs_at(tracing::Level::WARN, || {
        act(&workspace, &Request::ShowOnMap(target), cx);
    });
    assert!(log.contains("no map to show"), "{log}");
    assert_eq!(
        world.browsers.launches(),
        Vec::<(String, String)>::new(),
        "nothing opened"
    );
    assert_eq!(told(cx), []);
}
