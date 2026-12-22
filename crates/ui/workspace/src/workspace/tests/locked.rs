/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/22 15:56:57.953868
+ Revised: 	2026/12/22 18:31:19.008768
*/

//! What stays reachable while the app isn't licensed: the notice of a new version and Settings, over the licence screen.

use super::{
    made_up::{Licensed, World, version_out},
    read, remembering, setup,
};
use crate::{Progress, Tray, Workspace, workspace::locked::LockedPage};
use bounty_board_ui_shared::{
    driver::Inspect,
    tab::{Request, TabId},
};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::Value;

/// A locked window whose licence screen has the notice and Settings above it.
fn locked_window<'a>(
    world: &World,
    cx: &'a mut TestAppContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    bounty_board_i18n::choose("en");
    world.data.with(|model| model.licensed = false);
    let setup = crate::Setup {
        make_lock: world.make_lock(),
        ..setup(world, Tray::None)
    };
    let placement = world.settings.now().view.window.clone();
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::new(setup, placement, window, cx));
    workspace.update(cx, |workspace, _| {
        workspace.asks.is_minimized = |_| false;
        workspace.asks.border = |_| bounty_board_settings::Border::default();
        workspace.asks.put = super::licence::put::record;
    });
    cx.run_until_parked();
    (workspace, cx)
}

fn told(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Value {
    cx.run_until_parked();
    cx.update(|window, cx| workspace.read(cx).inspect(window, cx))
}

fn page(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> LockedPage {
    workspace.read_with(cx, |workspace, _| workspace.locked_page)
}

fn click_notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
    workspace.update(cx, Workspace::click_update);
    cx.run_until_parked();
}

/// A copy whose licence stopped holding finds the version that fixes it: the licence screen offers it, and a click
/// installs it there.
#[gpui::test]
fn regression_a_new_version_is_offered_and_installed_from_the_licence_screen(
    cx: &mut TestAppContext,
) {
    let world = remembering(|_| ());
    *world.doors.offer.borrow_mut() = Some(version_out(Progress::Waiting));
    *world.doors.installs.borrow_mut() = true;
    let (workspace, cx) = locked_window(&world, cx);
    let state = told(&workspace, cx);
    assert_eq!(state["locked"], true);
    assert_eq!(state["header"]["update"], "Install 1.2.0");
    click_notice(&workspace, cx);
    assert_eq!(world.asked(), ["act"]);
    assert_eq!(
        page(&workspace, cx),
        LockedPage::Licence,
        "installed from where it was clicked"
    );
    assert_eq!(
        world.seen(TabId::Settings).made,
        0,
        "the tabs wait for the licence"
    );
}

/// A notice that only tells of the version opens the Settings of the licence screen at Updates, as the tabs' one does.
#[gpui::test]
fn test_a_notice_that_only_tells_opens_settings_at_updates_while_locked(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    *world.doors.offer.borrow_mut() = Some(version_out(Progress::Waiting));
    let (workspace, cx) = locked_window(&world, cx);
    click_notice(&workspace, cx);
    assert_eq!(world.asked(), ["act", "reveal updates"]);
    assert_eq!(page(&workspace, cx), LockedPage::Settings);
    assert_eq!(
        world.locked_settings.borrow().refreshed,
        1,
        "read as it opens"
    );
    let state = told(&workspace, cx);
    assert_eq!(state["locked_page"], "Settings");
    assert_eq!(state["locked_settings"]["made"], 1);
    assert!(
        world.settings.now().view.tab != "settings",
        "the tabs' place is kept"
    );
}

#[gpui::test]
fn test_settings_opens_from_the_licence_screen_and_goes_back_to_it(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = locked_window(&world, cx);
    assert_eq!(told(&workspace, cx)["header"]["update"], Value::Null);
    workspace.update(cx, Workspace::open_locked_settings);
    assert_eq!(page(&workspace, cx), LockedPage::Settings);
    cx.update(|window, _| window.blur()); // a field of Settings had it
    workspace.update_in(cx, Workspace::back_to_licence);
    assert_eq!(page(&workspace, cx), LockedPage::Licence);
    assert_eq!(
        told(&workspace, cx)["lock"]["focused"],
        true,
        "the key field takes the keyboard"
    );
}

/// The licence stopped holding (Settings' Check now said so): the licence screen comes back with the keyboard at its
/// key field, so the key can be typed at once.
#[gpui::test]
fn regression_a_licence_that_stops_holding_gives_the_key_field_the_keyboard(
    cx: &mut TestAppContext,
) {
    let world = remembering(|_| ());
    let (workspace, cx) = locked_window(&world, cx);
    world.data.look_at_licence(Licensed::Yes);
    assert_eq!(told(&workspace, cx)["locked"], false);
    cx.update(|window, _| window.blur());
    world.data.look_at_licence(Licensed::No);
    let told = told(&workspace, cx);
    assert_eq!(told["locked"], true);
    assert_eq!(told["lock"]["focused"], true, "{told:#}");
}

/// Licensed from Settings and locked again later: the licence screen comes back, not the Settings left open.
#[gpui::test]
fn unit_a_licence_that_holds_again_leaves_settings_for_the_next_lock(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = locked_window(&world, cx);
    workspace.update(cx, Workspace::open_locked_settings);
    world.data.look_at_licence(Licensed::Yes);
    read(&workspace, cx);
    assert_eq!(told(&workspace, cx)["locked"], false);
    world.data.look_at_licence(Licensed::No);
    assert_eq!(told(&workspace, cx)["locked"], true);
    assert_eq!(page(&workspace, cx), LockedPage::Licence);
}

/// Check now in Settings asks the licence server outside the daily check: the window follows what it found.
#[gpui::test]
fn regression_a_licence_checked_from_settings_is_followed(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = super::window(&world, Tray::None, cx);
    workspace.update(cx, |workspace, _| {
        workspace.asks.put = super::licence::put::record
    });
    world.data.with(|model| model.licensed = false); // nobody is told: Settings' check tells nobody
    workspace.update(cx, |workspace, cx| {
        workspace.act_on(&Request::FollowLicence, cx)
    });
    assert_eq!(told(&workspace, cx)["locked"], true);
}

/// The Settings of the licence screen asks only for what may be done while locked: the map and the checks wait with
/// the tabs, and nothing it asks moves the tab the app opens on.
#[gpui::test]
fn regression_settings_over_the_licence_screen_cannot_reach_the_tabs(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = locked_window(&world, cx);
    workspace.update(cx, Workspace::open_locked_settings);
    let opened_on = world.settings.now().view.tab.clone();
    for asked in [Request::PickHomeOnMap, Request::CheckNow] {
        workspace.update(cx, |workspace, cx| workspace.act_on(&asked, cx));
    }
    cx.run_until_parked();
    assert_eq!(
        world.data.with(|model| model.checks),
        0,
        "no check while locked"
    );
    assert!(world.asked().is_empty(), "the map wasn't asked");
    assert_eq!(world.settings.now().view.tab, opened_on);
    assert_eq!(page(&workspace, cx), LockedPage::Settings);
}
