/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/20 15:59:23.651248
+ Revised: 	2026/12/23 17:23:09.296258
*/

//! Installing a new version from the section or the header: its progress, Restart to update, and why it failed.

use super::{checked, section};
use crate::tests::{
    made_up::{NEW, World, locked},
    shown::{Shown, act, show},
};
use bounty_board_core::log_capture::logs_at;
use bounty_board_update::{
    Action, InstallPhase, InstallState, UpdateError, UpdateProblem,
    testing::{Files, Gate, Outcome, release_with},
};
use gpui::TestAppContext;
use serde_json::{Value, json};
use std::path::PathBuf;
use tracing::Level;

/// The main button's words, and what it does.
pub(super) fn primary(shown: &mut Shown) -> Value {
    section(shown)["primary"].clone()
}

/// What a click on the main button does.
pub(super) fn press(shown: &mut Shown) {
    let (tab, updates) = (shown.tab.clone(), shown.updates.clone());
    let offered = updates.read_with(shown.cx, |updates, _| updates.primary());
    let action = offered.expect("a button").action;
    let section = tab.read_with(shown.cx, |tab, _| tab.updates.clone());
    section.update(shown.cx, |updates, cx| updates.act(action, cx));
    shown.cx.run_until_parked();
}

pub(super) fn until_phase(shown: &mut Shown, phase: InstallPhase) -> InstallState {
    let installs = shown.world.installs.clone();
    shown.until("in that phase", |_| installs.state().phase == phase);
    shown.cx.run_until_parked();
    installs.state()
}

/// The new version found, in an app that can install it.
pub(super) fn packaged() -> World {
    checked(World::new().packaged())
}

/// The same, downloaded already.
fn ready() -> World {
    let world = packaged();
    let offered = world.updates.status().offered.expect("a new version");
    world.installs.prepare(&offered);
    world
}

/// The same, its download having failed with `problem`.
fn failed(problem: UpdateProblem) -> World {
    let world = packaged();
    let error = UpdateError::new(problem, "the details");
    world.downloader.set_outcome(Outcome::Fail(error));
    let offered = world.updates.status().offered.expect("a new version");
    world.installs.prepare(&offered);
    world
}

#[gpui::test]
fn test_from_source_there_is_no_install_button(cx: &mut TestAppContext) {
    let mut shown = show(checked(World::new().built_from_source()), cx);
    assert_eq!(primary(&mut shown), Value::Null);
}

/// A build from source is updated with git: it offers nothing about new versions, in the section or the header.
#[gpui::test]
fn regression_from_source_only_the_version_and_how_to_update_it_are_shown(cx: &mut TestAppContext) {
    let mut shown = show(checked(World::new().built_from_source()), cx);
    let told = section(&mut shown);
    assert_eq!(told["from_source"], true);
    assert_eq!(told["version"], "Version 0.16.1");
    let how = "This copy was built from source. Update it with git pull and a new build.";
    assert_eq!(told["result"], json!([how, "Quiet"]));
    assert_eq!(told["buttons"], json!([]));
    let header = shown
        .updates
        .read_with(shown.cx, |updates, _| updates.header());
    assert_eq!(header, None, "no notice in the header");
}

#[gpui::test]
fn unit_from_source_check_now_asks_nobody(cx: &mut TestAppContext) {
    let world = World::new().built_from_source();
    let shown = show(world, cx);
    let section = shown.tab.read_with(shown.cx, |tab, _| tab.updates.clone());
    section.update(shown.cx, |updates, cx| updates.check_now(cx));
    shown.cx.run_until_parked();
    assert_eq!(shown.world.feed.calls(), 0, "no source asked");
}

#[gpui::test]
fn test_packaged_a_new_version_offers_install_on_its_own_row(cx: &mut TestAppContext) {
    let mut shown = show(packaged(), cx);
    assert_eq!(primary(&mut shown), json!(["Install 99.0.0", "Install"]));
}

#[gpui::test]
fn test_a_release_without_its_zip_offers_no_install(cx: &mut TestAppContext) {
    let world = World::new().packaged();
    world.feed.set(Ok(release_with(NEW, Files::None)));
    let mut shown = show(checked(world), cx);
    assert_eq!(primary(&mut shown), Value::Null);
}

#[gpui::test]
fn test_install_downloads_with_progress_then_offers_restart(cx: &mut TestAppContext) {
    let world = packaged();
    let hold = Gate::default();
    *locked(&world.downloader.hold) = Some(hold.clone());
    *locked(&world.downloader.steps) = vec![500];
    let mut shown = show(world, cx);
    press(&mut shown);
    assert!(shown.world.installs.state().busy());
    let half = json!(["Downloading 99.0.0… 50%", "Wait"]);
    shown.until("half of it", |told| told["updates"]["primary"] == half);
    hold.open();
    until_phase(&mut shown, InstallPhase::Ready);
    assert_eq!(primary(&mut shown), json!(["Restart to update", "Restart"]));
    let line = section(&mut shown)["install"].clone();
    let line = line[0].as_str().unwrap_or_default();
    assert!(
        line.starts_with("Version 99.0.0 is downloaded and checked"),
        "{line}"
    );
}

#[gpui::test]
fn test_without_a_size_the_download_counts_megabytes(cx: &mut TestAppContext) {
    let world = packaged();
    let hold = Gate::default();
    *locked(&world.downloader.hold) = Some(hold.clone());
    *locked(&world.downloader.total) = None;
    *locked(&world.downloader.steps) = vec![12 * 1024 * 1024];
    let mut shown = show(world, cx);
    press(&mut shown);
    let counted = json!(["Downloading 99.0.0… 12 MB", "Wait"]);
    shown.until("counted", |told| told["updates"]["primary"] == counted);
    let header = shown
        .updates
        .read_with(shown.cx, |updates, _| updates.header());
    assert_eq!(header.expect("a notice").label, "Downloading… 12 MB");
    hold.open();
    until_phase(&mut shown, InstallPhase::Ready);
}

#[gpui::test]
fn test_a_failed_install_says_why_and_offers_install_again(cx: &mut TestAppContext) {
    let mut left = None;
    let failures = [
        (
            UpdateProblem::Damaged,
            "the download is damaged (checksum mismatch). Try again.",
        ),
        (
            UpdateProblem::NoExe,
            "the download doesn't contain bounty-board.exe.",
        ),
        (
            UpdateProblem::Unreachable,
            "the download didn't come through.",
        ),
        (
            UpdateProblem::Unsigned,
            "this update isn't signed by Bounty Board, so it wasn't installed.",
        ),
    ];
    for (problem, words) in failures {
        drop(left.take());
        let mut shown = show(failed(problem), cx);
        let line = section(&mut shown)["install"].clone();
        let text = line[0].as_str().unwrap_or_default();
        let expected = format!("Couldn't install version 99.0.0: {words}");
        assert!(text.starts_with(&expected), "{text}");
        assert_eq!(line[1], "Wrong");
        assert_eq!(primary(&mut shown), json!(["Install 99.0.0", "Install"]));
        left = Some(shown.close());
    }
}

#[gpui::test]
fn test_a_folder_that_cant_be_written_is_named(cx: &mut TestAppContext) {
    let world = packaged();
    let folder = PathBuf::from(r"C:\Program Files\Bounty Board");
    *locked(&world.installer.app) = Some(folder);
    *locked(&world.installer.access) = bounty_board_update::FolderAccess::Refused;
    let mut shown = show(world, cx);
    press(&mut shown);
    until_phase(&mut shown, InstallPhase::Failed);
    let line = section(&mut shown)["install"][0].clone();
    let line = line.as_str().unwrap_or_default();
    let named = r"can't update the app folder C:\Program Files\Bounty Board";
    assert!(line.contains(named), "{line}");
}

#[gpui::test]
fn test_a_download_stopped_by_quitting_shows_no_error(cx: &mut TestAppContext) {
    let mut shown = show(failed(UpdateProblem::Cancelled), cx);
    assert_eq!(section(&mut shown)["install"], Value::Null);
}

/// The app is quit once the new version was started: it waits for this one to end.
#[gpui::test]
fn test_restart_to_update_starts_the_helper_then_quits(cx: &mut TestAppContext) {
    let mut shown = show(ready(), cx);
    let meanwhile = act!(shown, updates, |updates, cx| {
        updates.act(Action::Restart, cx);
        updates.act(Action::Restart, cx); // a second click does nothing
        let told = updates.told(cx);
        (told["primary"].clone(), told["cancel"].clone())
    });
    let (meanwhile, cancel) = meanwhile;
    assert_eq!(meanwhile, json!(["Restart to update", "Wait"]), "dimmed");
    assert_eq!(cancel, false, "nothing to cancel while it is put in place");
    let installer = shown.world.installer.clone();
    shown.until("quit", |_| installer.order().contains(&"quit"));
    assert_eq!(installer.order(), ["helper", "quit"]);
}

#[gpui::test]
fn test_a_helper_that_wont_start_says_so_and_the_app_keeps_running(cx: &mut TestAppContext) {
    let world = ready();
    let refused = UpdateError::new(UpdateProblem::Start, "Access is denied");
    *locked(&world.installer.error) = Some(refused);
    let mut shown = show(world, cx);
    press(&mut shown);
    let why = "Couldn't install version 99.0.0: the update couldn't be started. The details are in the log.";
    assert_eq!(shown.failure(), why);
    assert_eq!(shown.world.installer.order(), ["helper"], "not quit");
    assert_eq!(primary(&mut shown), json!(["Install 99.0.0", "Install"]));
}

#[gpui::test]
fn test_install_with_nothing_offered_does_nothing(cx: &mut TestAppContext) {
    let mut shown = show(World::new().packaged(), cx);
    let updates = shown.updates.clone();
    let ((), log) = logs_at(Level::WARN, || {
        updates.update(shown.cx, crate::UpdateActions::install);
    });
    assert_eq!(shown.world.installs.state().phase, InstallPhase::Idle);
    assert!(log.contains("no version offered"), "{log}");
    assert!(shown.messages().is_empty());
}

#[gpui::test]
fn test_restart_with_nothing_ready_shows_nothing(cx: &mut TestAppContext) {
    let mut shown = show(World::new().packaged(), cx);
    let updates = shown.updates.clone();
    updates.update(shown.cx, crate::UpdateActions::restart);
    shown.until("looked at", |told| told["updates"]["restarting"] == false);
    assert!(shown.messages().is_empty());
    assert!(shown.world.installer.order().is_empty());
}

/// Each try that fails is told, and once only however often the window is drawn.
#[gpui::test]
fn unit_a_failure_is_told_once_for_each_try(cx: &mut TestAppContext) {
    let mut shown = show(failed(UpdateProblem::Damaged), cx);
    let updates = shown.updates.clone();
    updates.update(shown.cx, crate::UpdateActions::look_again);
    updates.update(shown.cx, crate::UpdateActions::look_again);
    assert_eq!(shown.messages().len(), 1);
    press(&mut shown);
    until_phase(&mut shown, InstallPhase::Failed);
    let (_, said) = shown.message();
    assert!(said.contains("checksum mismatch"), "{said}");
}

/// The header offers what the section does.
#[gpui::test]
fn unit_the_header_installs_then_restarts(cx: &mut TestAppContext) {
    let mut shown = show(packaged(), cx);
    let updates = shown.updates.clone();
    let acted = updates.update(shown.cx, crate::UpdateActions::act_from_header);
    assert!(acted);
    until_phase(&mut shown, InstallPhase::Ready);
    assert!(updates.update(shown.cx, crate::UpdateActions::act_from_header));
    let installer = shown.world.installer.clone();
    shown.until("quit", |_| installer.order().contains(&"quit"));
}

#[gpui::test]
fn unit_a_header_that_only_tells_opens_settings(cx: &mut TestAppContext) {
    let world = World::new();
    world.feed.set(Ok(release_with(NEW, Files::Unsigned)));
    let mut shown = show(checked(world), cx);
    let updates = shown.updates.clone();
    assert!(!updates.update(shown.cx, crate::UpdateActions::act_from_header));
    assert!(!shown.world.installs.state().busy());
    shown.told();
}
