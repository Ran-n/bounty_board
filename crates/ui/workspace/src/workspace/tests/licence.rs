/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.137258
+ Revised: 	2026/12/20 11:52:11.820370
*/

//! The licence lock: the tabs while the app is licensed, the licence screen otherwise.

use super::{made_up::Licensed, read, remembering, window};
use crate::{Tray, Workspace};
use bounty_board_ui_shared::tab::TabId;
use gpui::{Entity, TestAppContext, VisualTestContext};

fn locked(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    workspace.read_with(cx, |workspace, _| !workspace.licensed)
}

#[gpui::test]
fn unit_the_tabs_are_made_once_licensed_and_what_waited_runs(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    world.data.with(|model| model.licensed = false);
    let (workspace, cx) = window(&world, Tray::None, cx);
    assert!(locked(&workspace, cx));
    assert_eq!(world.seen(TabId::Regionals).made, 0);
    cx.simulate_keystrokes("a");
    world.data.look_at_licence(Licensed::Yes);
    assert!(!locked(&workspace, cx));
    read(&workspace, cx);
    let tournaments = world.seen(TabId::Regionals);
    assert_eq!(tournaments.made, 1);
    assert_eq!(tournaments.keys, "", "nobody was there to take it");
    assert_eq!(world.data.with(|model| model.resumed), 1);
}

/// An activation and the background check can both report the same licence: the tabs are made once, and nothing that
/// runs is started again.
#[gpui::test]
fn unit_a_licence_confirmed_twice_builds_the_tabs_once(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::None, cx);
    world.data.look_at_licence(Licensed::Yes);
    world.data.look_at_licence(Licensed::Yes);
    assert!(!locked(&workspace, cx));
    assert_eq!(world.seen(TabId::Regionals).made, 1);
    assert_eq!(world.data.with(|model| model.resumed), 0);
}
