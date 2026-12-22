/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 11:12:48.137258
+ Revised: 	2026/12/22 12:14:03.073397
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

/// What the app does as the window opens runs once, before the licence screen is made, whether the app is licensed or
/// not; an activation later doesn't run it again.
#[gpui::test]
fn unit_the_window_opening_is_told_once_licensed_or_not(cx: &mut TestAppContext) {
    use std::{cell::RefCell, rc::Rc};
    let world = remembering(|_| ());
    world.data.with(|model| model.licensed = false);
    let told: Rc<RefCell<Vec<&str>>> = Rc::default();
    let (opening, locking) = (Rc::clone(&told), Rc::clone(&told));
    let empty_lock = crate::empty::make_lock();
    let setup = crate::Setup {
        on_open: Rc::new(move |_, _| opening.borrow_mut().push("opened")),
        make_lock: Rc::new(move |window, cx| {
            locking.borrow_mut().push("locked");
            empty_lock(window, cx)
        }),
        ..super::setup(&world, Tray::None)
    };
    let placement = world.settings.now().view.window.clone();
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::new(setup, placement, window, cx));
    assert!(locked(&workspace, cx));
    world.data.look_at_licence(Licensed::Yes);
    assert!(!locked(&workspace, cx));
    assert_eq!(*told.borrow(), ["opened", "locked"]);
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

/// Where the window was put, as the tests' stand-in for Windows heard it.
pub(super) mod put {
    use crate::visibility::Put;
    use std::cell::RefCell;

    thread_local! {
        static PUT: RefCell<Vec<Put>> = const { RefCell::new(Vec::new()) };
    }

    pub fn record(_: &gpui::Window, put: Put) {
        PUT.with(|seen| seen.borrow_mut().push(put));
    }

    pub fn seen() -> Vec<Put> {
        PUT.with(|seen| seen.borrow().clone())
    }
}

/// The background check says the licence no longer holds: the tabs' state is saved first, the licence screen comes back,
/// and the window shows itself, even from the tray, to say why the alerts stopped.
#[gpui::test]
fn test_a_licence_revoked_while_running_brings_the_screen_back(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::Shown, cx);
    workspace.update(cx, |workspace, _| workspace.asks.put = put::record);
    cx.simulate_keystrokes("p o r t o");
    world.data.with(|model| model.licensed = false);
    world.data.look_at_licence(Licensed::No);
    assert!(locked(&workspace, cx));
    assert_eq!(
        world.settings.now().view.regionals.query,
        "porto",
        "the tabs' state was saved first"
    );
    assert_eq!(
        put::seen(),
        [crate::visibility::Put::Back],
        "shown from the tray"
    );
}

/// A window opened out of sight and never shown is shown the way a person's Open shows it, which puts it in its place;
/// after that, the window counts as shown.
#[gpui::test]
fn unit_a_licence_revoked_before_the_window_was_ever_shown_brings_it_back(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    let (workspace, cx) = window(&world, Tray::Shown, cx);
    workspace.update(cx, |workspace, _| {
        workspace.asks.put = put::record;
        workspace.opened_out_of_sight();
    });
    world.data.with(|model| model.licensed = false);
    world.data.look_at_licence(Licensed::No);
    assert!(locked(&workspace, cx));
    assert_eq!(put::seen(), [crate::visibility::Put::Back]);
    assert!(workspace.read_with(cx, |workspace, _| !workspace.never_shown));
}

#[gpui::test]
fn test_a_licence_confirmed_in_the_background_opens_the_tabs(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    world.data.with(|model| model.licensed = false);
    let (workspace, cx) = window(&world, Tray::None, cx);
    assert!(locked(&workspace, cx));
    world.data.look_at_licence(Licensed::Yes);
    assert!(!locked(&workspace, cx));
    read(&workspace, cx);
    assert_eq!(world.seen(TabId::Regionals).made, 1);
    assert_eq!(
        world.data.with(|model| model.resumed),
        1,
        "what waited runs"
    );
}

/// A check that says what was known already changes nothing: the screen shown is the one made at the start.
#[gpui::test]
fn test_a_change_that_changes_nothing_rebuilds_nothing(cx: &mut TestAppContext) {
    let world = remembering(|_| ());
    world.data.with(|model| model.licensed = false);
    let (workspace, cx) = window(&world, Tray::None, cx);
    let before = workspace.read_with(cx, |workspace, _| workspace.lock.view().entity_id());
    world.data.look_at_licence(Licensed::No);
    assert!(locked(&workspace, cx));
    let after = workspace.read_with(cx, |workspace, _| workspace.lock.view().entity_id());
    assert_eq!(before, after);
    assert_eq!(world.seen(TabId::Regionals).made, 0);
}
