/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:19.183709
+ Revised: 	2026/12/20 17:09:10.587025
*/

//! The app on this PC: the tray, start at logon, the browser, the folders and the log
//! (`test_settings_sections.py`, `test_browser.py`, `test_views.py`,
//! `test_views_state_and_map.py`).

use super::{
    made_up::{World, folders},
    shown::{Shown, act, show},
};
use crate::sections::system::{DEFAULT_KEY, Folder};
use bounty_board_core::log_capture::logs_at;
use gpui::TestAppContext;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use tracing::Level;

const NOT_SAVED: &str = "Could not save the setting:";

#[gpui::test]
fn test_settings_close_to_tray_switch_saves(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    assert!(!shown.world.current().close_to_tray);
    act!(shown, system, |system, cx| system.close_to_tray(&true, cx));
    assert!(shown.world.current().close_to_tray);
}

fn start_at_logon(shown: &mut Shown) {
    act!(shown, system, |system, cx| system.start_at_logon(&true, cx));
}

fn logon_changed(shown: &mut Shown) {
    shown.until("changed", |told| told["system"]["changing_logon"] == false);
}

#[gpui::test]
fn test_start_at_logon_switched_on(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let dimmed = act!(shown, system, |system, cx| {
        system.start_at_logon(&true, cx);
        system.told()["changing_logon"].clone()
    });
    assert_eq!(dimmed, true, "dimmed");
    logon_changed(&mut shown);
    assert!(shown.world.current().start_at_logon);
    assert!(shown.world.autostart.enabled.load(Ordering::Relaxed));
}

#[gpui::test]
fn test_start_at_logon_refused_by_windows_switches_back(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.autostart.fail.store(true, Ordering::Relaxed);
    let ((), log) = logs_at(Level::ERROR, || {
        start_at_logon(&mut shown);
        logon_changed(&mut shown);
    });
    assert!(!shown.world.current().start_at_logon);
    let why = "Could not change start at logon: Windows didn't allow it (no permission there).";
    assert_eq!(shown.failure(), why);
    assert!(log.contains("changing start at logon failed"), "{log}");
}

#[gpui::test]
fn unit_start_at_logon_that_cannot_be_saved_says_so(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.refuse_saves();
    start_at_logon(&mut shown);
    let said = shown.failure();
    assert!(said.starts_with(NOT_SAVED), "{said}");
}

// ------------------------------------------------------------- the browser

fn with_browsers(saved: &str) -> World {
    let world = World::new();
    world.install_browsers();
    world.change(|settings| saved.clone_into(&mut settings.browser));
    world
}

fn pick(shown: &mut Shown, key: &str) -> Value {
    act!(shown, system, |system, cx| system.pick_browser(key, cx));
    shown.told()["system"].clone()
}

#[gpui::test]
fn test_the_list_starts_with_the_default_then_browsers_by_name(cx: &mut TestAppContext) {
    let system = show(with_browsers(""), cx).told()["system"].clone();
    let listed = json!(["Windows default browser", "Brave", "Firefox"]);
    assert_eq!(system["browsers"], listed);
    assert_eq!(system["browser"], DEFAULT_KEY);
}

#[gpui::test]
fn test_picking_a_browser_saves_it_and_the_default_saves_empty(cx: &mut TestAppContext) {
    let mut shown = show(with_browsers(""), cx);
    let system = pick(&mut shown, "FIREFOX.EXE");
    assert_eq!(shown.world.current().browser, "FIREFOX.EXE");
    assert_eq!(system["browser"], "FIREFOX.EXE");
    pick(&mut shown, DEFAULT_KEY);
    assert_eq!(shown.world.current().browser, "");
}

#[gpui::test]
fn test_the_missing_note_shows_only_when_the_saved_browser_is_gone(cx: &mut TestAppContext) {
    let mut shown = show(with_browsers(""), cx);
    assert_eq!(shown.told()["system"]["browser_missing"], false);
    let world = shown.close();
    world.change(|settings| "Opera".clone_into(&mut settings.browser));
    let mut shown = show(world, cx);
    let system = shown.told()["system"].clone();
    assert_eq!(system["browser_missing"], true);
    assert_eq!(system["browser"], DEFAULT_KEY);
    assert_eq!(pick(&mut shown, "Brave")["browser_missing"], false);
}

#[gpui::test]
fn test_a_browser_pick_that_cannot_be_saved_goes_back_to_the_saved_browser(
    cx: &mut TestAppContext,
) {
    let mut shown = show(with_browsers("FIREFOX.EXE"), cx);
    shown.world.refuse_saves();
    let (system, log) = logs_at(Level::ERROR, || pick(&mut shown, "Brave"));
    assert_eq!(system["browser"], "FIREFOX.EXE");
    assert_eq!(shown.world.current().browser, "FIREFOX.EXE");
    assert!(shown.failure().starts_with(NOT_SAVED));
    assert!(log.contains("choosing the browser failed"), "{log}");
}

#[gpui::test]
fn test_a_browser_pick_that_cannot_be_saved_falls_back_to_the_default_when_the_saved_one_is_gone(
    cx: &mut TestAppContext,
) {
    let mut shown = show(with_browsers("Opera"), cx);
    assert_eq!(shown.told()["system"]["browser"], DEFAULT_KEY);
    shown.world.refuse_saves();
    assert_eq!(pick(&mut shown, "Brave")["browser"], DEFAULT_KEY);
}

// ------------------------------------------------------------- the folders and the log

#[gpui::test]
fn test_debug_log_switch_saves(cx: &mut TestAppContext) {
    let shown = show(World::new(), cx);
    assert!(!shown.world.current().debug_log);
    act!(shown, system, |system, cx| system.detailed_log(&true, cx));
    assert!(shown.world.current().debug_log);
}

fn open(shown: &mut Shown, folder: Folder) {
    act!(shown, system, |system, cx| system.open(folder, cx));
}

#[gpui::test]
fn test_open_logs_folder_opens_the_logs_dir(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    open(&mut shown, Folder::Logs);
    let opener = shown.world.opener.clone();
    shown.until("opened", |_| !opener.opened().is_empty());
    assert_eq!(opener.opened(), [folders().logs]);
    open(&mut shown, Folder::Data);
    shown.until("opened", |_| opener.opened().len() == 2);
    assert_eq!(opener.opened()[1], folders().data);
}

/// A second click while Windows is slow to show the folder opened it twice.
#[gpui::test]
fn regression_a_folder_is_opened_once_with_its_button_dimmed_meanwhile(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    let opening = act!(shown, system, |system, cx| {
        system.open(Folder::Logs, cx);
        system.open(Folder::Logs, cx);
        system.told()["opening"].clone()
    });
    assert_eq!(opening, json!(["Logs"]), "dimmed, the other folder's not");
    shown.until("opened", |told| told["system"]["opening"] == json!([]));
    assert_eq!(shown.world.opener.opened(), [folders().logs]);
    open(&mut shown, Folder::Logs);
    shown.until("opened again", |told| {
        told["system"]["opening"] == json!([])
    });
    assert_eq!(shown.world.opener.opened().len(), 2);
}

#[gpui::test]
fn test_open_logs_folder_failure_shows_and_logs(cx: &mut TestAppContext) {
    let mut shown = show(World::new(), cx);
    shown.world.opener.fail.store(true, Ordering::Relaxed);
    let (said, log) = logs_at(Level::ERROR, || {
        open(&mut shown, Folder::Logs);
        shown.failure()
    });
    let why = "Could not open the folder: Windows refused it. The details are in the log.";
    assert_eq!(said, why);
    assert!(log.contains("no explorer"), "{log}");
    assert_eq!(shown.told()["system"]["opening"], json!([]), "free again");
}
